use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};
use polymo_workspace::{EcosystemId, Project, ProjectId, Version, Workspace};

use crate::{
    Change, Format, LEDGER_FILE, Outcome, Plan, Published, Release, ValidationError,
    ValidationIssue,
    changelog::update_changelog,
    interfaces::{
        Forge, NoteStore, PullRequest, Releaser, Repository, Rule, RuleInput, Target, TargetContext,
    },
    ledger::Ledger,
    plan::{PlanError, PlanInput},
    publish::{PublishInput, publish},
    text::{describe_issues, describe_preview, describe_releases},
};

pub struct Config {
    pub releasers: BTreeMap<EcosystemId, Box<dyn Releaser>>,
    pub notes: Box<dyn NoteStore>,
    /// What pull requests have to follow.
    pub rules: Vec<Box<dyn Rule>>,
    /// Where every release goes after its ecosystem's registry, in this order.
    pub targets: Vec<Box<dyn Target>>,
    pub repository: Box<dyn Repository>,
    pub forge: Option<Box<dyn Forge>>,
    pub format: Box<dyn Format>,
    /// Projects that aren't released for now. Their notes wait.
    pub hold_back: Vec<String>,
    /// The branch that releases are made from.
    pub main_branch: String,
    /// The branch of the pull request that collects what will be released.
    pub release_branch: String,
}

/// What happened to the pull request that collects what will be released.
pub enum PullRequestUpdate {
    Saved {
        url: String,
    },
    /// It's closed, if there was one.
    NothingToRelease,
    /// The main branch has newer commits, so it stays as it was.
    Outdated,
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

    fn releaser_of(&self, project: &Project) -> &'a dyn Releaser {
        let releaser = self.config.releasers.get(&project.ecosystem);
        releaser.expect("every ecosystem should have a releaser").as_ref()
    }

    fn targets_of(&self, project: &Project) -> Vec<&'a dyn Target> {
        let registry = self.releaser_of(project).registry().into_iter();
        registry
            .chain(self.config.targets.iter().map(AsRef::as_ref))
            .filter(|target| target.accepts(project))
            .collect()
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
            ledger: &Ledger::load(&self.workspace.root)?,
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
        let (changes, mut issues) = self.config.notes.read(self.workspace)?;
        issues.extend(self.find_unclear());
        self.create_plan(changes, issues)
    }

    /// Most languages publish a project that doesn't say anything, so an app where someone forgot to
    /// turn that off would be uploaded. An upload can't be taken back.
    fn find_unclear(&self) -> impl Iterator<Item = ValidationIssue> {
        let unclear =
            |project: &&Project| project.version.is_some() && project.visibility.is_none();
        self.workspace.projects().filter(unclear).map(|project| ValidationIssue {
            message: format!("{} doesn't say if it's public or private.", project.id()),
            help: self.releaser_of(project).visibility_help().map(Into::into),
        })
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

    /// The release notes that a pull request adds, as a comment for whoever reviews it.
    pub fn preview(&self, base: Option<&str>) -> Result<String> {
        let files = self.config.repository.changed_files(self.base(base))?;
        let (mut changes, issues) = self.config.notes.read(self.workspace)?;
        changes.retain(|change| files.contains(&change.file));
        match self.create_plan(changes, issues) {
            Ok(Plan { releases, .. }) => {
                Ok(describe_preview(&releases, self.config.format.as_ref()))
            }
            Err(PlanError::Invalid(error)) => Ok(describe_issues(&error)),
            Err(PlanError::Other(error)) => Err(error),
        }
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

    /// Creates or updates the pull request that releases everything when it's merged.
    pub fn save_pull_request(&self) -> Result<PullRequestUpdate> {
        let Config { repository, release_branch, main_branch, format, .. } = self.config;
        // Someone can continue an old release after more was merged, and the pull request is newer
        if repository.is_behind(main_branch)? {
            return Ok(PullRequestUpdate::Outdated);
        }
        let forge = self.forge()?;
        let Plan { releases, released_changes } = self.plan()?;
        if releases.is_empty() {
            forge.close_pull_request(release_branch)?;
            return Ok(PullRequestUpdate::NothingToRelease);
        }
        repository.push_branch(release_branch, "Release", &mut || {
            self.write(&releases, &released_changes)
        })?;
        let url = forge.save_pull_request(&PullRequest {
            branch: release_branch,
            base: main_branch,
            title: "Release",
            body: &describe_releases(&releases, format.as_ref()),
        })?;
        Ok(PullRequestUpdate::Saved { url })
    }

    pub fn comment(&self, pull_request: u64, base: Option<&str>) -> Result<()> {
        self.forge()?.save_comment(pull_request, &self.preview(base)?)
    }

    fn forge(&self) -> Result<&dyn Forge> {
        self.config.forge.as_deref().context("The config has no forge, like GitHub.")
    }

    /// Whether the current commit is the one that wrote the latest versions.
    pub fn is_release(&self) -> Result<bool> {
        let last = self.config.repository.last_commit_of(LEDGER_FILE)?;
        Ok(last.is_some() && last == Some(self.config.repository.current_commit()?))
    }

    /// Publishes every release that isn't everywhere yet. Returns whether all of them are now.
    pub fn publish(&self, dry_run: bool, on_result: &mut dyn FnMut(&Published)) -> Result<bool> {
        let Config { repository, forge, format, .. } = self.config;
        let releases = Ledger::load(&self.workspace.root)?.releases(self.workspace);
        if releases.is_empty() {
            return Ok(true);
        }
        let issues = self.find_publish_issues(&releases)?;
        if !issues.is_empty() {
            return Err(ValidationError { issues }.into());
        }
        let mut is_complete = true;
        let input = PublishInput {
            workspace: self.workspace,
            releases: &releases,
            targets_of: &|project| self.targets_of(project),
            context: TargetContext {
                root: &self.workspace.root,
                commit: &repository.current_commit()?,
                repository: repository.as_ref(),
                forge: forge.as_deref(),
                format: format.as_ref(),
            },
            dry_run,
        };
        publish(&input, &mut |result| {
            is_complete &= matches!(result.outcome, Outcome::There | Outcome::Published);
            on_result(result);
        });
        Ok(is_complete)
    }

    /// Makes sure that what gets published is exactly what the release says.
    fn find_publish_issues(&self, releases: &[Release]) -> Result<Vec<ValidationIssue>> {
        let repository = &self.config.repository;
        // Another commit can have changes that no version or release note mentions
        if !self.is_release()? {
            return Ok(vec![match repository.last_commit_of(LEDGER_FILE)? {
                Some(commit) => ValidationIssue::new(format!(
                    "The latest release is commit {commit}, which isn't this one."
                ))
                .with_help("Check out that commit first."),
                None => ValidationIssue::new(format!("{LEDGER_FILE} isn't committed."))
                    .with_help("Commit the release first."),
            }]);
        }
        if repository.has_uncommitted_changes()? {
            let issue = ValidationIssue::new("There are uncommitted changes.");
            return Ok(vec![issue.with_help("Commit or remove them first.")]);
        }
        let mismatches = releases.iter().filter(|release| {
            self.releaser_of(release.project).stores_versions()
                && release.project.version.as_ref() != Some(&release.version)
        });
        Ok(mismatches
            .map(|Release { project, version, .. }| {
                let actual = project.version.as_ref().map_or("without a version", Version::as_str);
                let message =
                    format!("{} is {actual}, but was released as {version}.", project.id());
                ValidationIssue::new(message).with_help("Only change versions with a note.")
            })
            .collect())
    }
}
