use std::{
    cmp::max,
    collections::{BTreeMap, BTreeSet},
};

use anyhow::Result;
use polymo_workspace::{Project, ProjectId, Workspace};

use crate::{Bump, Note, Problem, Release, Text, interfaces::ReleaseEcosystem};

/// Which projects get a new version.
pub struct Plan<'a> {
    /// In the order they have to be published, so dependencies come first.
    pub releases: Vec<Release<'a>>,
    /// The notes these releases use up.
    pub notes: Vec<Note<'a>>,
    pub problems: Vec<Problem>,
}

pub struct PlanInput<'a, 'b> {
    pub workspace: &'a Workspace,
    pub notes: Vec<Note<'a>>,
    pub held_back: &'b BTreeSet<ProjectId>,
    pub ecosystem_of: &'b dyn Fn(&Project) -> &'b dyn ReleaseEcosystem,
}

impl<'a> Plan<'a> {
    pub fn create(input: PlanInput<'a, '_>) -> Result<Self> {
        let PlanInput { workspace, notes, held_back, ecosystem_of } = input;
        let mut problems = vec![];

        let notes = find_ready(notes, held_back, &mut problems);
        let bumps = find_bumps(&notes, workspace, held_back, &mut problems);

        let mut releases = vec![];
        for project in workspace.sorted_by_dependency() {
            let (Some(bump), Some(current)) = (bumps.get(&project.id()), &project.version) else {
                continue;
            };
            let ecosystem = ecosystem_of(project);
            let Ok(version) = ecosystem.version_scheme().next(current, *bump) else {
                problems.push(Problem::new(
                    format!(
                        "{} has the version {current}, which can't be increased.",
                        project.id()
                    ),
                    "",
                ));
                continue;
            };
            if let Some(message) = ecosystem.find_problem(&workspace.root, project, &version)? {
                problems.push(Problem::new(message, ""));
            }
            releases.push(Release {
                project,
                bump: *bump,
                tag: format!("{}@{version}", project.name),
                version,
                texts: find_texts(&notes, project),
            });
        }
        Ok(Self { releases, notes, problems })
    }
}

/// Leaves out the notes of projects that are held back.
fn find_ready<'a>(
    notes: Vec<Note<'a>>,
    held_back: &BTreeSet<ProjectId>,
    problems: &mut Vec<Problem>,
) -> Vec<Note<'a>> {
    let mut ready = vec![];
    for note in notes {
        let ids = note.changes.iter().map(|change| change.project.id());
        let waiting: Vec<_> = ids.filter(|id| held_back.contains(id)).collect();
        if waiting.is_empty() {
            ready.push(note);
        } else if waiting.len() < note.changes.len() {
            let names: Vec<_> = waiting.iter().map(ProjectId::to_string).collect();
            problems.push(Problem::new(
                format!(
                    "{} lists {}, which is held back, together with projects that aren't.",
                    note.file,
                    names.join(" and "),
                ),
                "Split it into two notes.",
            ));
        }
    }
    ready
}

fn find_bumps(
    notes: &[Note],
    workspace: &Workspace,
    held_back: &BTreeSet<ProjectId>,
    problems: &mut Vec<Problem>,
) -> BTreeMap<ProjectId, Bump> {
    let mut bumps = BTreeMap::new();
    for note in notes {
        for change in &note.changes {
            let project = change.project;
            if project.version.is_none() {
                problems.push(Problem::new(
                    format!("{} lists {}, which has no version.", note.file, project.id()),
                    format!(
                        "Add one to its manifest in {}, or remove it from the note.",
                        project.path
                    ),
                ));
            } else if let Some(bump) = change.bump {
                bumps
                    .entry(project.id())
                    .and_modify(|current| *current = max(*current, bump))
                    .or_insert(bump);
            }
        }
    }
    // Dependencies come first, so this also reaches the dependents of the projects it adds
    for project in workspace.sorted_by_dependency() {
        let mut dependencies = workspace.dependencies_of(project);
        let has_new_dependency =
            dependencies.any(|dependency| bumps.contains_key(&dependency.id()));
        if has_new_dependency && project.version.is_some() && !held_back.contains(&project.id()) {
            bumps.entry(project.id()).or_insert(Bump::Patch);
        }
    }
    bumps
}

fn find_texts(notes: &[Note], project: &Project) -> Vec<Text> {
    let mut texts = vec![];
    for note in notes.iter().filter(|note| !note.text.is_empty()) {
        let own = note.changes.iter().filter(|change| change.project == project);
        for bump in own.filter_map(|change| change.bump) {
            texts.push(Text { bump, text: note.text.clone() });
        }
    }
    texts
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use polymo_workspace::{Ecosystem, EcosystemId, Version, Visibility};

    use super::*;
    use crate::{Change, SemanticVersions, VersionScheme};

    static FAKE: EcosystemId = EcosystemId::new("fake");

    /// A language where nothing has to be read or written.
    struct Fake;

    impl Ecosystem for Fake {
        fn id(&self) -> &EcosystemId {
            &FAKE
        }

        fn find_projects(&self, _root: &Path) -> Result<Vec<Project>> {
            Ok(vec![])
        }

        fn validate_version(&self, _version: &Version) -> Result<()> {
            Ok(())
        }
    }

    impl ReleaseEcosystem for Fake {
        fn write_versions(&self, _root: &Path, _releases: &[&Release]) -> Result<()> {
            Ok(())
        }

        fn version_scheme(&self) -> &dyn VersionScheme {
            &SemanticVersions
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

    fn note<'a>(workspace: &'a Workspace, changes: &[(&str, &str)], text: &str) -> Note<'a> {
        let changes = changes.iter().map(|(name, bump)| Change {
            project: workspace.get(name).unwrap(),
            bump: Bump::parse(bump).unwrap(),
        });
        Note { file: "note.md".into(), changes: changes.collect(), text: text.into() }
    }

    fn plan<'a>(workspace: &'a Workspace, notes: Vec<Note<'a>>, held_back: &[&str]) -> Plan<'a> {
        let held_back = held_back.iter().map(|name| workspace.get(name).unwrap().id()).collect();
        Plan::create(PlanInput {
            workspace,
            notes,
            held_back: &held_back,
            ecosystem_of: &|_| &Fake,
        })
        .unwrap()
    }

    /// Every release as `name version`, with how many texts it got.
    fn describe(plan: &Plan) -> BTreeMap<String, usize> {
        let releases = plan.releases.iter();
        releases
            .map(|release| {
                (format!("{} {}", release.project.name, release.version), release.texts.len())
            })
            .collect()
    }

    fn expect<const N: usize>(releases: [(&str, usize); N]) -> BTreeMap<String, usize> {
        releases.map(|(release, texts)| (release.into(), texts)).into()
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
        assert_eq!(plan.problems[0].help, "Split it into two notes.");
    }
}
