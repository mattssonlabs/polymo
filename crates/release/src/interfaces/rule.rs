use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use polymo_workspace::{Project, Workspace};

use crate::{Note, Problem};

/// Something a pull request has to follow. Each repo picks its own.
pub trait Rule {
    fn check(&self, change: &PullRequestChange) -> Result<Vec<Problem>>;
}

/// What a pull request changes, compared with the branch it goes into.
pub struct PullRequestChange<'a> {
    pub workspace: &'a Workspace,
    /// Relative to the root of the repo.
    pub files: Vec<String>,
    /// Every note that's waiting, also the ones from earlier pull requests.
    pub notes: Vec<Note<'a>>,
    /// Projects that this pull request itself gives a new version, which only a release does.
    pub releases: BTreeSet<&'a Project>,
    /// External dependencies that a project gets a new version of.
    pub updates: BTreeMap<&'a Project, Vec<String>>,
    pub held_back: BTreeSet<&'a Project>,
}

impl<'a> PullRequestChange<'a> {
    /// The notes that this pull request adds or edits.
    pub fn own_notes(&self) -> impl Iterator<Item = &Note<'a>> {
        self.notes.iter().filter(|note| self.files.contains(&note.file))
    }
}
