use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};

use anyhow::{Context, Result};
use polymo_workspace::{Project, Workspace};

use crate::{
    Format, LEDGER_FILE, Note, Outcome, Plan, Problem, Problems, Published, Release,
    changelog::update_changelog,
    interfaces::{
        Forge, NoteStore, PullRequest, PullRequestChange, ReleaseEcosystem, Repository, Rule,
        Target, TargetContext,
    },
    ledger::Ledger,
    plan::PlanInput,
    publish::{PublishInput, publish},
    text::{describe_change, describe_releases},
};

/// Everything Polymo Release depends on, which the caller chooses.
pub struct Config {
    pub ecosystems: Vec<Box<dyn ReleaseEcosystem>>,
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
        let found = ecosystems.find(|ecosystem| ecosystem.id() == project.ecosystem);
        found.expect("the workspace was loaded with the same ecosystems").as_ref()
    }

    fn targets_of(&self, project: &Project) -> Vec<&'a dyn Target> {
        let registry = self.ecosystem_of(project).registry().into_iter();
        registry
            .chain(self.config.targets.iter().map(AsRef::as_ref))
            .filter(|target| target.accepts(project))
            .collect()
    }

    fn create_plan(&self, notes: Vec<Note<'a>>) -> Result<Plan<'a>> {
        Plan::create(PlanInput {
            workspace: self.workspace,
            notes,
            ledger: &Ledger::load(&self.workspace.root)?,
            held_back: &self.held_back,
            ecosystem_of: &|project| self.ecosystem_of(project),
        })
    }

    /// What the waiting notes will release.
    pub fn plan(&self) -> Result<Plan<'a>> {
        let (notes, mut problems) = self.config.notes.read(self.workspace)?;
        let mut plan = self.create_plan(notes)?;
        problems.append(&mut plan.problems);
        problems.extend(self.find_unclear());
        Ok(Plan { problems, ..plan })
    }

    /// Most languages publish a project that doesn't say anything, so an app where someone forgot to
    /// turn that off would be uploaded. An upload can't be taken back.
    fn find_unclear(&self) -> impl Iterator<Item = Problem> {
        let projects = self.workspace.projects().iter();
        let unclear = |project: &&Project| project.version.is_some() && project.published.is_none();
        projects.filter(unclear).map(|project| {
            Problem::new(
                format!("{} doesn't say if it's published.", self.workspace.name_of(project)),
                self.ecosystem_of(project).published_help(),
            )
        })
    }

    fn base<'b>(&'b self, base: Option<&'b str>) -> &'b str {
        base.unwrap_or(&self.config.main_branch)
    }

    /// Finds what has to be fixed in a pull request that goes into `base`.
    pub fn check(&self, base: Option<&str>) -> Result<Vec<Problem>> {
        let Config { repository, rules, notes, .. } = self.config;
        let base = self.base(base);
        let before = Ledger::parse(repository.read_from(base, LEDGER_FILE)?.as_deref())?;
        let now = Ledger::load(&self.workspace.root)?;
        let is_new = |project: &&Project| {
            let key = project.key();
            now.version_of(&key).is_some() && now.version_of(&key) != before.version_of(&key)
        };
        let change = PullRequestChange {
            workspace: self.workspace,
            files: repository.changed_files(base)?,
            notes: notes.read(self.workspace)?.0,
            releases: self.workspace.projects().iter().filter(is_new).collect(),
            updates: self.find_updates(base)?,
            held_back: self.held_back.clone(),
        };
        let mut problems = self.plan()?.problems;
        for rule in rules {
            problems.extend(rule.check(&change)?);
        }
        Ok(problems)
    }

    /// Compares every lockfile with the one on `base`.
    fn find_updates(&self, base: &str) -> Result<BTreeMap<&'a Project, Vec<String>>> {
        let mut updates = BTreeMap::new();
        for ecosystem in &self.config.ecosystems {
            let Some(lockfile) = ecosystem.lockfile() else { continue };
            let Some(before) = self.config.repository.read_from(base, lockfile.path())? else {
                continue;
            };
            let Ok(now) = fs::read_to_string(self.workspace.root.join(lockfile.path())) else {
                continue;
            };
            if before == now {
                continue;
            }
            let read = |content| {
                lockfile.read(content).with_context(|| format!("Can't read {}", lockfile.path()))
            };
            let (before, now) = (read(&before)?, read(&now)?);
            let projects = self.workspace.projects().iter();
            for project in projects.filter(|project| project.ecosystem == ecosystem.id()) {
                let find = |lock: &'_ BTreeMap<String, BTreeSet<String>>| {
                    lock.get(&project.path).or_else(|| lock.get(&project.name)).cloned()
                };
                // A new project has no earlier dependencies to compare with
                let (Some(before), Some(now)) = (find(&before), find(&now)) else { continue };
                let new: Vec<_> = now.difference(&before).cloned().collect();
                if !new.is_empty() {
                    updates.insert(project, new);
                }
            }
        }
        Ok(updates)
    }

    /// The release notes that a pull request adds, as a comment for whoever reviews it.
    pub fn preview(&self, base: Option<&str>) -> Result<String> {
        let files = self.config.repository.changed_files(self.base(base))?;
        let (mut notes, _) = self.config.notes.read(self.workspace)?;
        notes.retain(|note| files.contains(&note.file));
        let Plan { releases, .. } = self.create_plan(notes)?;
        Ok(describe_change(&releases, self.workspace, self.config.format.as_ref()))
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
            let is_own = |release: &&Release| release.project.ecosystem == ecosystem.id();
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

    /// Creates or updates the pull request that releases everything when it's merged. Returns its
    /// URL, or nothing if there's nothing to release.
    pub fn save_pull_request(&self) -> Result<Option<String>> {
        let Config { repository, release_branch, main_branch, format, .. } = self.config;
        let forge = self.forge()?;
        let Plan { releases, notes, problems } = self.plan()?;
        Problems::check(problems)?;
        if releases.is_empty() {
            forge.close_pull_request(release_branch)?;
            return Ok(None);
        }
        repository.push_branch(release_branch, "Release", &mut || self.write(&releases, &notes))?;
        let url = forge.save_pull_request(&PullRequest {
            branch: release_branch,
            base: main_branch,
            title: "Release",
            body: &describe_releases(&releases, self.workspace, format.as_ref()),
        })?;
        Ok(Some(url))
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
        Problems::check(self.find_publish_problems(&releases)?)?;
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
    fn find_publish_problems(&self, releases: &[Release]) -> Result<Vec<Problem>> {
        let repository = &self.config.repository;
        // Another commit can have changes that no version or release note mentions
        if !self.is_release()? {
            return Ok(vec![match repository.last_commit_of(LEDGER_FILE)? {
                Some(commit) => Problem::new(
                    format!("The latest release is commit {commit}, which isn't this one."),
                    "Check out that commit first.",
                ),
                None => Problem::new(
                    format!("{LEDGER_FILE} isn't committed."),
                    "Commit the release first.",
                ),
            }]);
        }
        if repository.has_uncommitted_changes()? {
            let help = "Commit or remove them first.";
            return Ok(vec![Problem::new("There are uncommitted changes.", help)]);
        }
        let mismatches = releases.iter().filter(|release| {
            self.ecosystem_of(release.project).stores_versions()
                && release.project.version.as_ref() != Some(&release.version)
        });
        Ok(mismatches
            .map(|Release { project, version, .. }| {
                let name = self.workspace.name_of(project);
                let actual = project.version.as_deref().unwrap_or("without a version");
                Problem::new(
                    format!("{name} is {actual}, but was released as {version}."),
                    "Only change versions with a note.",
                )
            })
            .collect())
    }
}
