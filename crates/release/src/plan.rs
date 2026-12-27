use std::{
    cmp::max,
    collections::{BTreeMap, BTreeSet},
};

use anyhow::Result;
use polymo_workspace::{EcosystemId, Project, ProjectId, Workspace};
use thiserror::Error;

use crate::{
    Bump, Change, ProjectBump, Release, ReleaseNote, ValidationError, ValidationIssue,
    interfaces::Releaser, ledger::Ledger,
};

#[derive(Debug)]
pub struct Plan<'a> {
    /// In the order they have to be published, so dependencies come first.
    pub releases: Vec<Release<'a>>,
    pub released_changes: Vec<Change<'a>>,
}

#[derive(Debug, Error)]
#[error(transparent)]
pub enum PlanError {
    Invalid(#[from] ValidationError),
    Other(#[from] anyhow::Error),
}

pub struct PlanInput<'a, 'b> {
    pub workspace: &'a Workspace,
    pub changes: Vec<Change<'a>>,
    pub ledger: &'b Ledger,
    pub held_back: &'b BTreeSet<ProjectId>,
    pub releasers: &'b BTreeMap<EcosystemId, Box<dyn Releaser>>,
}

impl<'a> Plan<'a> {
    pub fn create(input: PlanInput<'a, '_>) -> Result<Self, PlanError> {
        let PlanInput { workspace, changes, ledger, held_back, releasers } = input;
        let mut issues = vec![];

        let released_changes = changes_to_release(changes, held_back, &mut issues);
        issues.extend(find_missing_versions(&released_changes));
        let mut bumps = combine_bumps(&released_changes);
        bump_dependents(&mut bumps, workspace, held_back);

        let mut releases = vec![];
        for project in workspace.sorted_by_dependency() {
            let (Some(bump), Some(version)) = (bumps.get(&project.id()), &project.version) else {
                continue;
            };
            let releaser = releasers.get(&project.ecosystem);
            let releaser = releaser.expect("every ecosystem should have a releaser");
            let current = match ledger.version_of(project) {
                // Without a version in a file, the ledger can be ahead of what has been tagged
                Some(last)
                    if !releaser.stores_versions()
                        && releaser.version_scheme().compare(last, version).is_gt() =>
                {
                    last
                }
                _ => version,
            };
            let Ok(version) = releaser.version_scheme().next(current, *bump) else {
                issues.push(ValidationIssue::new(format!(
                    "{} has the version {current}, which can't be increased.",
                    project.id()
                )));
                continue;
            };
            let release = Release {
                project,
                bump: *bump,
                tag: releaser.tag(project, &version),
                version,
                notes: collect_release_notes(&released_changes, project),
            };
            issues.extend(releaser.validate_release(&workspace.root, &release)?);
            releases.push(release);
        }
        if !issues.is_empty() {
            return Err(ValidationError { issues }.into());
        }
        Ok(Self { releases, released_changes })
    }
}

/// Leaves out the changes of projects that are held back.
fn changes_to_release<'a>(
    changes: Vec<Change<'a>>,
    held_back: &BTreeSet<ProjectId>,
    issues: &mut Vec<ValidationIssue>,
) -> Vec<Change<'a>> {
    let mut ready = vec![];
    for change in changes {
        let ids = change.bumps.iter().map(|ProjectBump { project, .. }| project.id());
        let waiting: Vec<_> = ids.filter(|id| held_back.contains(id)).collect();
        if waiting.is_empty() {
            ready.push(change);
        } else if waiting.len() < change.bumps.len() {
            let names: Vec<_> = waiting.iter().map(ProjectId::to_string).collect();
            let message = format!(
                "{} lists {}, which is held back, together with projects that aren't.",
                change.file,
                names.join(" and "),
            );
            issues.push(ValidationIssue::new(message).with_help("Split it into two notes."));
        }
    }
    ready
}

fn find_missing_versions(changes: &[Change]) -> Vec<ValidationIssue> {
    let mut issues = vec![];
    for change in changes {
        let projects = change.bumps.iter().map(|ProjectBump { project, .. }| project);
        for project in projects.filter(|project| project.version.is_none()) {
            let id = project.id();
            let message = format!("{} lists {id}, which has no version.", change.file);
            issues.push(ValidationIssue::new(message).with_help(format!(
                "Add one to its manifest in {}, or remove it from the note.",
                project.path
            )));
        }
    }
    issues
}

/// The biggest bump that the changes have for each project.
fn combine_bumps(changes: &[Change]) -> BTreeMap<ProjectId, Bump> {
    let mut bumps = BTreeMap::new();
    for ProjectBump { project, bump } in changes.iter().flat_map(|change| &change.bumps) {
        if let Some(bump) = *bump {
            bumps
                .entry(project.id())
                .and_modify(|current| *current = max(*current, bump))
                .or_insert(bump);
        }
    }
    bumps
}

/// A project that depends on the code of another one only gets its new version by being released too.
fn bump_dependents(
    bumps: &mut BTreeMap<ProjectId, Bump>,
    workspace: &Workspace,
    held_back: &BTreeSet<ProjectId>,
) {
    // Dependencies come first, so this also reaches the dependents of the projects it adds
    for project in workspace.sorted_by_dependency() {
        let mut dependencies = workspace.dependencies_of(project);
        let has_new_dependency =
            dependencies.any(|dependency| bumps.contains_key(&dependency.id()));
        if has_new_dependency && project.version.is_some() && !held_back.contains(&project.id()) {
            bumps.entry(project.id()).or_insert(Bump::Patch);
        }
    }
}

fn collect_release_notes(changes: &[Change], project: &Project) -> Vec<ReleaseNote> {
    let mut notes = vec![];
    for change in changes.iter().filter(|change| !change.description.is_empty()) {
        let own = change.bumps.iter().filter(|own| own.project == project);
        for bump in own.filter_map(|own| own.bump) {
            notes.push(ReleaseNote { bump, description: change.description.clone() });
        }
    }
    notes
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use polymo_workspace::Visibility;

    use super::*;
    use crate::{SemanticVersions, VersionScheme, interfaces::Target};

    static FAKE: EcosystemId = EcosystemId::new("fake");

    /// A language where nothing has to be read or written.
    struct Fake;

    impl Releaser for Fake {
        fn write_versions(&self, _root: &Path, _releases: &[&Release]) -> Result<()> {
            Ok(())
        }

        fn version_scheme(&self) -> &dyn VersionScheme {
            &SemanticVersions
        }

        fn registry(&self) -> Option<&dyn Target> {
            None
        }

        fn visibility_help(&self) -> Option<&'static str> {
            None
        }

        fn validate_release(
            &self,
            _root: &Path,
            _release: &Release,
        ) -> Result<Vec<ValidationIssue>> {
            Ok(vec![])
        }
    }

    /// `api` and `ui` depend on `prices`, `admin` on both of them, and `web` on `ui`.
    fn workspace() -> Workspace {
        let dependencies = [
            ("prices", vec![]),
            ("api", vec!["prices"]),
            ("ui", vec!["prices"]),
            ("admin", vec!["api", "ui"]),
            ("web", vec!["ui"]),
        ];
        let projects = dependencies.map(|(name, dependencies)| Project {
            path: name.into(),
            ecosystem: FAKE.clone(),
            name: name.into(),
            version: Some("1.0.0".into()),
            visibility: Some(Visibility::Private),
            dependencies: dependencies
                .into_iter()
                .map(|name| ProjectId::new(FAKE.clone(), name.into()))
                .collect(),
        });
        Workspace::new(PathBuf::new(), projects.into(), &BTreeMap::new()).unwrap()
    }

    fn change<'a>(
        workspace: &'a Workspace,
        bumps: &[(&str, &str)],
        description: &str,
    ) -> Change<'a> {
        let bumps = bumps.iter().map(|(name, bump)| ProjectBump {
            project: workspace.get(name).unwrap(),
            bump: Bump::parse(bump).unwrap(),
        });
        Change { file: "note.md".into(), description: description.into(), bumps: bumps.collect() }
    }

    fn plan<'a>(
        workspace: &'a Workspace,
        changes: Vec<Change<'a>>,
        held_back: &[&str],
    ) -> Result<Plan<'a>, PlanError> {
        let held_back = held_back.iter().map(|name| workspace.get(name).unwrap().id()).collect();
        let releasers = BTreeMap::from([(FAKE.clone(), Box::new(Fake) as Box<dyn Releaser>)]);
        Plan::create(PlanInput {
            workspace,
            changes,
            ledger: &Ledger::default(),
            held_back: &held_back,
            releasers: &releasers,
        })
    }

    /// Every release as `name version`, with how many notes it got.
    fn describe(plan: &Plan) -> BTreeMap<String, usize> {
        let releases = plan.releases.iter();
        releases
            .map(|release| {
                (format!("{} {}", release.project.name, release.version), release.notes.len())
            })
            .collect()
    }

    fn expect<const N: usize>(releases: [(&str, usize); N]) -> BTreeMap<String, usize> {
        releases.map(|(release, notes)| (release.into(), notes)).into()
    }

    #[test]
    fn the_biggest_type_wins_and_reaches_every_dependent() {
        let workspace = workspace();
        let changes = vec![
            change(&workspace, &[("prices", "minor"), ("api", "none")], "Prices in SEK"),
            change(&workspace, &[("prices", "patch"), ("api", "patch")], "Totals are rounded"),
        ];
        let plan = plan(&workspace, changes, &[]).unwrap();
        let expected = [
            ("prices 1.1.0", 2),
            ("api 1.0.1", 1),
            ("ui 1.0.1", 0),
            ("admin 1.0.1", 0),
            ("web 1.0.1", 0),
        ];
        assert_eq!(describe(&plan), expect(expected));
    }

    #[test]
    fn a_project_is_only_bumped_once() {
        let workspace = workspace();
        let changes = vec![
            change(&workspace, &[("prices", "patch")], "Fixed"),
            change(&workspace, &[("prices", "patch"), ("api", "minor")], "New currency"),
        ];
        let plan = plan(&workspace, changes, &[]).unwrap();
        let expected = [
            ("prices 1.0.1", 2),
            // Its own bump is bigger than the one for its dependency
            ("api 1.1.0", 1),
            ("ui 1.0.1", 0),
            // Two of its dependencies have a new version
            ("admin 1.0.1", 0),
            ("web 1.0.1", 0),
        ];
        assert_eq!(describe(&plan), expect(expected));
    }

    #[test]
    fn a_project_that_is_held_back_keeps_its_notes() {
        let workspace = workspace();
        let changes = vec![
            change(&workspace, &[("ui", "patch")], "Fixed"),
            change(&workspace, &[("web", "minor")], "New start page"),
        ];
        let plan = plan(&workspace, changes, &["web"]).unwrap();
        assert_eq!(describe(&plan), expect([("ui 1.0.1", 1), ("admin 1.0.1", 0)]));
        assert_eq!(plan.released_changes.len(), 1);
    }

    #[test]
    fn a_note_cannot_mix_projects_that_are_held_back_with_others() {
        let workspace = workspace();
        let changes = vec![change(&workspace, &[("ui", "patch"), ("web", "minor")], "Fixed")];
        let error = plan(&workspace, changes, &["web"]).unwrap_err();
        assert!(error.to_string().ends_with("Split it into two notes."), "{error}");
    }
}
