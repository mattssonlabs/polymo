use std::collections::BTreeSet;

use anyhow::Result;
use polymo_workspace::{ProjectId, Workspace};
use relative_path::RelativePathBuf;

use crate::{Change, ValidationIssue};

/// Something a pull request has to follow. Each repo picks its own.
pub trait Rule {
    fn validate(&self, input: &RuleInput) -> Result<Vec<ValidationIssue>>;
}

/// What a pull request changes, compared with the branch it goes into.
pub struct RuleInput<'a> {
    pub workspace: &'a Workspace,
    /// From the root of the repo.
    pub files: Vec<RelativePathBuf>,
    /// Every change that's waiting, also the ones from earlier pull requests.
    pub changes: Vec<Change<'a>>,
    /// Projects that this pull request itself gives a new version, which only a release does.
    pub releases: BTreeSet<ProjectId>,
    pub held_back: BTreeSet<ProjectId>,
}

impl<'a> RuleInput<'a> {
    /// The changes that this pull request adds or edits.
    pub fn own_changes(&self) -> impl Iterator<Item = &Change<'a>> {
        self.changes.iter().filter(|change| self.files.contains(&change.file))
    }
}
