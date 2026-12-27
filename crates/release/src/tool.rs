use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use polymo_workspace::{EcosystemId, ProjectId, Workspace};

use crate::{
    Change, Format, Plan, Release, ValidationError, ValidationIssue,
    changelog::update_changelog,
    interfaces::{NoteStore, Releaser},
    ledger::Ledger,
    plan::{PlanError, PlanInput},
};

pub struct Config {
    pub releasers: BTreeMap<EcosystemId, Box<dyn Releaser>>,
    pub notes: Box<dyn NoteStore>,
    pub format: Box<dyn Format>,
    /// Projects that aren't released for now. Their notes wait.
    pub hold_back: Vec<String>,
}

pub struct ReleaseTool<'a> {
    workspace: &'a Workspace,
    config: &'a Config,
    held_back: BTreeSet<ProjectId>,
}

impl<'a> ReleaseTool<'a> {
    pub fn new(workspace: &'a Workspace, config: &'a Config) -> Result<Self> {
        let held_back = config.hold_back.iter().map(|name| Ok(workspace.get(name)?.id()));
        Ok(Self { workspace, config, held_back: held_back.collect::<Result<_>>()? })
    }

    /// Also fails with the issues that were found before.
    fn create_plan(
        &self,
        changes: Vec<Change<'a>>,
        mut issues: Vec<ValidationIssue>,
    ) -> Result<Plan<'a>, PlanError> {
        let plan = Plan::create(PlanInput {
            workspace: self.workspace,
            changes,
            held_back: &self.held_back,
            releasers: &self.config.releasers,
        });
        match plan {
            Ok(plan) if issues.is_empty() => Ok(plan),
            Ok(_) => Err(ValidationError { issues }.into()),
            Err(PlanError::Invalid(ValidationError { issues: more })) => {
                issues.extend(more);
                Err(ValidationError { issues }.into())
            }
            Err(error) => Err(error),
        }
    }

    /// What the waiting changes will release.
    pub fn plan(&self) -> Result<Plan<'a>, PlanError> {
        let (changes, issues) = self.config.notes.read(self.workspace)?;
        self.create_plan(changes, issues)
    }

    /// Writes the new versions, changelogs and lockfiles, and removes the notes.
    pub fn version(&self) -> Result<Vec<Release<'a>>> {
        let Plan { releases, released_changes } = self.plan()?;
        self.write(&releases, &released_changes)?;
        Ok(releases)
    }

    fn write(&self, releases: &[Release], changes: &[Change]) -> Result<()> {
        let root = &self.workspace.root;
        for (id, releaser) in &self.config.releasers {
            let is_own = |release: &&Release| release.project.ecosystem == *id;
            let own: Vec<_> = releases.iter().filter(is_own).collect();
            if !own.is_empty() {
                releaser.write_versions(root, &own)?;
            }
        }
        let mut ledger = Ledger::load(root)?;
        for release in releases {
            update_changelog(
                &self.workspace.absolute_path_of(release.project),
                release,
                self.config.format.as_ref(),
            )?;
            ledger.add(release);
        }
        if !releases.is_empty() {
            ledger.save(root)?;
        }
        self.config.notes.remove(self.workspace, changes)
    }
}
