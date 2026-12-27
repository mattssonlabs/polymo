use std::{
    cmp::max,
    collections::{BTreeMap, BTreeSet},
};

use anyhow::Result;
use polymo_workspace::{Project, Workspace};

use crate::{Bump, Note, Problem, Release, Text, interfaces::ReleaseEcosystem, ledger::Ledger};

/// Which projects get a new version.
pub struct Plan<'a> {
    /// In the order they have to be published, so a project comes after the ones it uses.
    pub releases: Vec<Release<'a>>,
    /// The notes these releases use up.
    pub notes: Vec<Note<'a>>,
    pub problems: Vec<Problem>,
}

pub struct PlanInput<'a, 'b> {
    pub workspace: &'a Workspace,
    pub notes: Vec<Note<'a>>,
    pub ledger: &'b Ledger,
    pub held_back: &'b BTreeSet<&'a Project>,
    pub ecosystem_of: &'b dyn Fn(&Project) -> &'b dyn ReleaseEcosystem,
}

impl<'a> Plan<'a> {
    pub fn create(input: PlanInput<'a, '_>) -> Result<Self> {
        let PlanInput { workspace, notes, ledger, held_back, ecosystem_of } = input;
        let mut problems = vec![];

        let notes = find_ready(notes, workspace, held_back, &mut problems);
        let bumps = find_bumps(&notes, workspace, held_back, &mut problems);

        let mut releases = vec![];
        for project in workspace.sorted_by_use() {
            let (Some(bump), Some(version)) = (bumps.get(project), &project.version) else {
                continue;
            };
            let ecosystem = ecosystem_of(project);
            let current = match ledger.version_of(&project.key()) {
                // Without a version in a file, the ledger can be ahead of what has been tagged
                Some(last)
                    if !ecosystem.stores_versions()
                        && ecosystem.versions().compare(last, version).is_gt() =>
                {
                    last
                }
                _ => version,
            };
            let Ok(version) = ecosystem.versions().next(current, *bump) else {
                let name = workspace.name_of(project);
                problems.push(Problem::new(
                    format!("{name} has the version {current}, which can't be increased."),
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
                tag: ecosystem.tag(project, &version),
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
    workspace: &Workspace,
    held_back: &BTreeSet<&Project>,
    problems: &mut Vec<Problem>,
) -> Vec<Note<'a>> {
    let mut ready = vec![];
    for note in notes {
        let projects = note.changes.iter().map(|change| change.project);
        let waiting: Vec<_> = projects.filter(|project| held_back.contains(project)).collect();
        if waiting.is_empty() {
            ready.push(note);
        } else if waiting.len() < note.changes.len() {
            let names: Vec<_> = waiting.iter().map(|project| workspace.name_of(project)).collect();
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

fn find_bumps<'a>(
    notes: &[Note<'a>],
    workspace: &'a Workspace,
    held_back: &BTreeSet<&Project>,
    problems: &mut Vec<Problem>,
) -> BTreeMap<&'a Project, Bump> {
    let mut bumps = BTreeMap::new();
    for note in notes {
        for change in &note.changes {
            let project = change.project;
            if project.version.is_none() {
                problems.push(Problem::new(
                    format!(
                        "{} lists {}, which has no version.",
                        note.file,
                        workspace.name_of(project)
                    ),
                    format!(
                        "Add one to its manifest in {}, or remove it from the note.",
                        project.path
                    ),
                ));
            } else if let Some(bump) = change.bump {
                bumps
                    .entry(project)
                    .and_modify(|current| *current = max(*current, bump))
                    .or_insert(bump);
            }
        }
    }
    // A project that only uses something that changed gets the smallest new version. This also goes
    // through the projects it adds, for projects that use each other in several steps.
    let mut queue: Vec<_> = bumps.keys().copied().collect();
    while let Some(project) = queue.pop() {
        for user in workspace.users_of(project) {
            if user.version.is_some() && !held_back.contains(user) && !bumps.contains_key(user) {
                bumps.insert(user, Bump::Patch);
                queue.push(user);
            }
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
