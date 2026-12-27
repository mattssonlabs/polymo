use std::{
    cmp::max,
    collections::{BTreeMap, BTreeSet},
};

use anyhow::Result;
use polymo_workspace::{Project, ProjectId, Workspace};

use crate::{Bump, ChangeNote, Problem, Release, ReleaseNote, interfaces::ReleaseEcosystem};

pub struct Plan<'a> {
    /// In the order they have to be published, so dependencies come first.
    pub releases: Vec<Release<'a>>,
    /// Without the ones that wait for a project that is held back.
    pub notes: Vec<ChangeNote<'a>>,
    pub problems: Vec<Problem>,
}

pub struct PlanInput<'a, 'b> {
    pub workspace: &'a Workspace,
    pub notes: Vec<ChangeNote<'a>>,
    pub held_back: &'b BTreeSet<ProjectId>,
    pub ecosystem_of: &'b dyn Fn(&Project) -> &'b dyn ReleaseEcosystem,
}

impl<'a> Plan<'a> {
    pub fn create(input: PlanInput<'a, '_>) -> Result<Self> {
        let PlanInput { workspace, notes, held_back, ecosystem_of } = input;
        let mut problems = vec![];

        let notes = notes_to_release(notes, held_back, &mut problems);
        problems.extend(find_missing_versions(&notes));
        let mut bumps = find_bumps(&notes);
        add_dependents(&mut bumps, workspace, held_back);

        let mut releases = vec![];
        for project in workspace.sorted_by_dependency() {
            let (Some(bump), Some(current)) = (bumps.get(&project.id()), &project.version) else {
                continue;
            };
            let ecosystem = ecosystem_of(project);
            let Ok(version) = ecosystem.version_scheme().next(current, *bump) else {
                problems.push(Problem::new(format!(
                    "{} has the version {current}, which can't be increased.",
                    project.id()
                )));
                continue;
            };
            let release = Release {
                project,
                bump: *bump,
                tag: format!("{}/{}@{version}", project.ecosystem, project.name),
                version,
                notes: find_release_notes(&notes, project),
            };
            problems.extend(ecosystem.validate_release(&workspace.root, &release)?);
            releases.push(release);
        }
        Ok(Self { releases, notes, problems })
    }
}

/// Leaves out the notes of projects that are held back.
fn notes_to_release<'a>(
    notes: Vec<ChangeNote<'a>>,
    held_back: &BTreeSet<ProjectId>,
    problems: &mut Vec<Problem>,
) -> Vec<ChangeNote<'a>> {
    let mut ready = vec![];
    for note in notes {
        let ids = note.changes.iter().map(|change| change.project.id());
        let waiting: Vec<_> = ids.filter(|id| held_back.contains(id)).collect();
        if waiting.is_empty() {
            ready.push(note);
        } else if waiting.len() < note.changes.len() {
            let names: Vec<_> = waiting.iter().map(ProjectId::to_string).collect();
            let message = format!(
                "{} lists {}, which is held back, together with projects that aren't.",
                note.file,
                names.join(" and "),
            );
            problems.push(Problem::new(message).with_help("Split it into two notes."));
        }
    }
    ready
}

fn find_missing_versions(notes: &[ChangeNote]) -> Vec<Problem> {
    let mut problems = vec![];
    for note in notes {
        let projects = note.changes.iter().map(|change| change.project);
        for project in projects.filter(|project| project.version.is_none()) {
            let id = project.id();
            let message = format!("{} lists {id}, which has no version.", note.file);
            problems.push(Problem::new(message).with_help(format!(
                "Add one to its manifest in {}, or remove it from the note.",
                project.path
            )));
        }
    }
    problems
}

/// The biggest bump that the notes have for each project.
fn find_bumps(notes: &[ChangeNote]) -> BTreeMap<ProjectId, Bump> {
    let mut bumps = BTreeMap::new();
    for change in notes.iter().flat_map(|note| &note.changes) {
        if let Some(bump) = change.bump {
            bumps
                .entry(change.project.id())
                .and_modify(|current| *current = max(*current, bump))
                .or_insert(bump);
        }
    }
    bumps
}

/// A project that depends on the code of another one only gets its new version by being released too.
fn add_dependents(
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

fn find_release_notes(notes: &[ChangeNote], project: &Project) -> Vec<ReleaseNote> {
    let mut release_notes = vec![];
    for note in notes.iter().filter(|note| !note.text.is_empty()) {
        let own = note.changes.iter().filter(|change| change.project == project);
        for bump in own.filter_map(|change| change.bump) {
            release_notes.push(ReleaseNote { bump, text: note.text.clone() });
        }
    }
    release_notes
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use polymo_workspace::{EcosystemId, Visibility};

    use super::*;
    use crate::{Change, SemanticVersions, VersionScheme};

    static FAKE: EcosystemId = EcosystemId::new("fake");

    /// A language where nothing has to be read or written.
    struct Fake;

    impl ReleaseEcosystem for Fake {
        fn write_versions(&self, _root: &Path, _releases: &[&Release]) -> Result<()> {
            Ok(())
        }

        fn version_scheme(&self) -> &dyn VersionScheme {
            &SemanticVersions
        }

        fn validate_release(&self, _root: &Path, _release: &Release) -> Result<Vec<Problem>> {
            Ok(vec![])
        }
    }

    /// `api` and `ui` depend on `prices`, and `admin` and `web` on `ui`.
    fn workspace() -> Workspace {
        let dependencies = [
            ("prices", vec![]),
            ("api", vec!["prices"]),
            ("ui", vec!["prices"]),
            ("admin", vec!["ui"]),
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

    fn note<'a>(workspace: &'a Workspace, changes: &[(&str, &str)], text: &str) -> ChangeNote<'a> {
        let changes = changes.iter().map(|(name, bump)| Change {
            project: workspace.get(name).unwrap(),
            bump: Bump::parse(bump).unwrap(),
        });
        ChangeNote { file: "note.md".into(), changes: changes.collect(), text: text.into() }
    }

    fn plan<'a>(
        workspace: &'a Workspace,
        notes: Vec<ChangeNote<'a>>,
        held_back: &[&str],
    ) -> Plan<'a> {
        let held_back = held_back.iter().map(|name| workspace.get(name).unwrap().id()).collect();
        Plan::create(PlanInput {
            workspace,
            notes,
            held_back: &held_back,
            ecosystem_of: &|_| &Fake,
        })
        .unwrap()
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
        let notes = vec![
            note(&workspace, &[("prices", "minor"), ("api", "none")], "Prices in SEK"),
            note(&workspace, &[("prices", "patch"), ("api", "patch")], "Totals are rounded"),
        ];
        let plan = plan(&workspace, notes, &[]);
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
    fn a_project_that_is_held_back_keeps_its_notes() {
        let workspace = workspace();
        let notes = vec![
            note(&workspace, &[("ui", "patch")], "Fixed"),
            note(&workspace, &[("web", "minor")], "New start page"),
        ];
        let plan = plan(&workspace, notes, &["web"]);
        assert_eq!(describe(&plan), expect([("ui 1.0.1", 1), ("admin 1.0.1", 0)]));
        assert_eq!(plan.notes.len(), 1);
    }

    #[test]
    fn a_note_cannot_mix_projects_that_are_held_back_with_others() {
        let workspace = workspace();
        let notes = vec![note(&workspace, &[("ui", "patch"), ("web", "minor")], "Fixed")];
        let plan = plan(&workspace, notes, &["web"]);
        assert_eq!(plan.problems[0].help.as_deref(), Some("Split it into two notes."));
    }
}
