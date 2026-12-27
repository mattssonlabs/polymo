use std::collections::BTreeSet;

use anyhow::Result;
use globset::{Glob, GlobSet};
use polymo_workspace::Project;

use crate::{
    ValidationIssue,
    interfaces::{Rule, RuleInput},
};

/// Fails when a project changes and no note lists it. A note can also say that nobody will notice the
/// change, so this only finds the ones that someone forgot.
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
    fn validate(&self, input: &RuleInput) -> Result<Vec<ValidationIssue>> {
        let workspace = input.workspace;
        let files = input.files.iter().filter(|file| !self.except.is_match(file.as_str()));
        let changed: BTreeSet<_> = files
            .flat_map(|file| workspace.owners_of(file))
            .filter(|project| project.version.is_some())
            .map(Project::id)
            .collect();
        let listed = input.own_changes().flat_map(|change| &change.bumps);
        let listed: BTreeSet<_> = listed.map(|listed| listed.project.id()).collect();
        let forgotten = changed.into_iter().filter(|id| {
            !listed.contains(id) && !input.releases.contains(id) && !input.held_back.contains(id)
        });
        Ok(forgotten
            .map(|id| {
                let message = format!("{id} changed, but no note in this pull request lists it.");
                ValidationIssue::new(message).with_help(format!(
                    "Run `polymo release add {id}=patch -m \"<what people will notice>\"`, or `polymo release add {id}=none` if it doesn't need a release.",
                ))
            })
            .collect())
    }
}
