use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use polymo_workspace::{EcosystemId, Project, ProjectId, Workspace};

use crate::{
    Change, Format, Plan, Release, ValidationError, ValidationIssue,
    changelog::update_changelog,
    interfaces::{NoteStore, Releaser, Repository, Rule, RuleInput},
    ledger::{LEDGER_FILE, Ledger},
    plan::{PlanError, PlanInput},
};

pub struct Config {
    pub releasers: BTreeMap<EcosystemId, Box<dyn Releaser>>,
    pub notes: Box<dyn NoteStore>,
    /// What pull requests have to follow.
    pub rules: Vec<Box<dyn Rule>>,
    pub repository: Box<dyn Repository>,
    pub format: Box<dyn Format>,
    /// Projects that aren't released for now. Their notes wait.
    pub hold_back: Vec<String>,
    /// The branch that releases are made from.
    pub main_branch: String,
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

    fn base<'b>(&'b self, base: Option<&'b str>) -> &'b str {
        base.unwrap_or(&self.config.main_branch)
    }

    /// Finds what has to be fixed in a pull request that goes into `base`.
    pub fn validate(&self, base: Option<&str>) -> Result<Vec<ValidationIssue>> {
        let Config { repository, rules, notes, .. } = self.config;
        let base = self.base(base);
        let before = Ledger::parse(repository.read_from(base, LEDGER_FILE)?.as_deref())?;
        let now = Ledger::load(&self.workspace.root)?;
        let is_new = |project: &&Project| {
            let version = now.version_of(project);
            version.is_some() && version != before.version_of(project)
        };
        let input = RuleInput {
            workspace: self.workspace,
            files: repository.changed_files(base)?,
            changes: notes.read(self.workspace)?.0,
            releases: self.workspace.projects().filter(is_new).map(Project::id).collect(),
            held_back: self.held_back.clone(),
        };
        let mut issues = match self.plan() {
            Ok(_) => vec![],
            Err(PlanError::Invalid(ValidationError { issues })) => issues,
            Err(PlanError::Other(error)) => return Err(error),
        };
        for rule in rules {
            issues.extend(rule.validate(&input)?);
        }
        Ok(issues)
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
