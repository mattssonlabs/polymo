use std::collections::BTreeSet;

use anyhow::Result;

use crate::{
    Problem,
    interfaces::{PullRequestChange, Rule},
};

/// Fails when a note has a text, but leaves out a project that uses one it lists. The text only
/// reaches the projects in the list, so someone has to decide if people will notice it there.
pub struct NotesListUsers;

impl Rule for NotesListUsers {
    fn check(&self, change: &PullRequestChange) -> Result<Vec<Problem>> {
        let mut problems = vec![];
        for note in change.notes.iter().filter(|note| !note.text.is_empty()) {
            let listed: BTreeSet<_> = note.changes.iter().map(|change| change.project).collect();
            let mut affected = listed.clone();
            let mut queue: Vec<_> = listed.iter().copied().collect();
            while let Some(project) = queue.pop() {
                queue.extend(
                    change.workspace.users_of(project).filter(|user| affected.insert(user)),
                );
            }
            for project in affected.difference(&listed) {
                if project.version.is_none() || change.held_back.contains(project) {
                    continue;
                }
                let name = change.workspace.name_of(project);
                problems.push(Problem::new(
                    format!("{} doesn't list {name}, which uses a project that it does list.", note.file),
                    format!(
                        "Add \"{name}\": patch if people will notice the change there, or \"{name}\": none if they won't.",
                    ),
                ));
            }
        }
        Ok(problems)
    }
}
