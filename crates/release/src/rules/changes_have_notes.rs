use std::collections::BTreeSet;

use anyhow::Result;
use globset::{Glob, GlobSet};
use polymo_workspace::Project;

use crate::{
    Problem,
    interfaces::{PullRequestChange, Rule},
};

/// Fails when a project changes without a note that releases it. Otherwise, the change would go out
/// with a later release, without anyone being told.
pub struct ChangesHaveNotes {
    except: GlobSet,
}

impl ChangesHaveNotes {
    /// Files that match one of the patterns in `except` can never go live, like tests.
    pub fn new(except: &[String]) -> Result<Self> {
        let mut patterns = GlobSet::builder();
        for pattern in except {
            patterns.add(Glob::new(pattern)?);
        }
        Ok(Self { except: patterns.build()? })
    }
}

impl Rule for ChangesHaveNotes {
    fn check(&self, change: &PullRequestChange) -> Result<Vec<Problem>> {
        let workspace = change.workspace;
        let files = change.files.iter().filter(|file| !self.except.is_match(file));
        let changed: BTreeSet<_> = files.flat_map(|file| workspace.owners_of(file)).collect();
        let listed = change.own_notes().flat_map(|note| &note.changes);
        let released = listed.filter(|change| change.bump.is_some()).map(|change| change.project);
        let covered: BTreeSet<_> = released
            .chain(change.releases.iter().copied())
            .chain(change.held_back.iter().copied())
            .collect();

        let find_reason = |project: &Project| {
            if changed.contains(project) {
                return Some("changed".into());
            }
            // A lockfile isn't part of what others install, so it only matters for the rest
            let updates = change.updates.get(project).filter(|_| !project.is_published())?;
            let more = match updates.len().saturating_sub(3) {
                0 => String::new(),
                more => format!(" and {more} more"),
            };
            Some(format!("gets {}{more}", updates[..updates.len().min(3)].join(", ")))
        };
        let projects = workspace.projects().iter();
        Ok(projects
            .filter(|project| project.version.is_some() && !covered.contains(project))
            .filter_map(|project| {
                let (name, reason) = (workspace.name_of(project), find_reason(project)?);
                Some(Problem::new(
                    format!("{name} {reason}, but no note in this pull request releases it."),
                    format!(
                        "Run `polymo release add {name}=patch -m \"<what people will notice>\"`, with an empty text if they won't notice anything.",
                    ),
                ))
            })
            .collect())
    }
}
