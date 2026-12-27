use std::collections::BTreeSet;

use anyhow::Result;
use polymo_workspace::{Project, Workspace};

use crate::{
    Format, Note, Plan, Problems, Release,
    changelog::update_changelog,
    interfaces::{NoteStore, ReleaseEcosystem},
    ledger::Ledger,
    plan::PlanInput,
};

/// Everything Polymo Release depends on, which the caller chooses.
pub struct Config {
    pub ecosystems: Vec<Box<dyn ReleaseEcosystem>>,
    pub notes: Box<dyn NoteStore>,
    pub format: Box<dyn Format>,
    /// Projects that aren't released for now. Their notes wait.
    pub hold_back: Vec<String>,
}

/// What the command line runs, and what other tools can build on.
pub struct ReleaseTool<'a> {
    workspace: &'a Workspace,
    config: &'a Config,
    held_back: BTreeSet<&'a Project>,
}

impl<'a> ReleaseTool<'a> {
    pub fn new(workspace: &'a Workspace, config: &'a Config) -> Result<Self> {
        let held_back = config.hold_back.iter().map(|name| workspace.get(name));
        Ok(Self { workspace, config, held_back: held_back.collect::<Result<_>>()? })
    }

    fn ecosystem_of(&self, project: &Project) -> &'a dyn ReleaseEcosystem {
        let mut ecosystems = self.config.ecosystems.iter();
        let found = ecosystems.find(|ecosystem| *ecosystem.id() == project.ecosystem);
        found.expect("the workspace was loaded with the same ecosystems").as_ref()
    }

    fn create_plan(&self, notes: Vec<Note<'a>>) -> Result<Plan<'a>> {
        Plan::create(PlanInput {
            workspace: self.workspace,
            notes,
            held_back: &self.held_back,
            ecosystem_of: &|project| self.ecosystem_of(project),
        })
    }

    /// What the waiting notes will release.
    pub fn plan(&self) -> Result<Plan<'a>> {
        let (notes, mut problems) = self.config.notes.read(self.workspace)?;
        let mut plan = self.create_plan(notes)?;
        problems.append(&mut plan.problems);
        Ok(Plan { problems, ..plan })
    }

    /// Writes the new versions, changelogs and lockfiles, and removes the notes.
    pub fn version(&self) -> Result<Vec<Release<'a>>> {
        let Plan { releases, notes, problems } = self.plan()?;
        Problems::check(problems)?;
        self.write(&releases, &notes)?;
        Ok(releases)
    }

    fn write(&self, releases: &[Release], notes: &[Note]) -> Result<()> {
        let root = &self.workspace.root;
        for ecosystem in &self.config.ecosystems {
            let is_own = |release: &&Release| release.project.ecosystem == *ecosystem.id();
            let own: Vec<_> = releases.iter().filter(is_own).collect();
            if !own.is_empty() {
                ecosystem.write_versions(root, &own)?;
            }
        }
        let mut ledger = Ledger::load(root)?;
        for release in releases {
            update_changelog(root, release, self.config.format.as_ref())?;
            ledger.add(release);
        }
        if !releases.is_empty() {
            ledger.save(root)?;
        }
        self.config.notes.remove(self.workspace, notes)
    }
}
