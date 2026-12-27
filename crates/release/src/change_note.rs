use polymo_workspace::Project;
use relative_path::RelativePathBuf;

use crate::Bump;

/// A file that says what a pull request changes, and for whom.
#[derive(Debug, Clone)]
pub struct ChangeNote<'a> {
    /// From the root of the repo.
    pub file: RelativePathBuf,
    pub changes: Vec<Change<'a>>,
    /// Empty when nobody will notice the change.
    pub text: String,
}

#[derive(Debug, Clone, Copy)]
pub struct Change<'a> {
    pub project: &'a Project,
    /// `None` when nobody will notice the change in this project.
    pub bump: Option<Bump>,
}
