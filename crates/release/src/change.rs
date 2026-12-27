use polymo_workspace::Project;
use relative_path::RelativePathBuf;

use crate::Bump;

/// What a note says: one description for all the projects that it lists.
#[derive(Debug, Clone)]
pub struct Change<'a> {
    /// The note, from the root of the repo.
    pub file: RelativePathBuf,
    /// Empty when nobody will notice the change.
    pub description: String,
    pub bumps: Vec<ProjectBump<'a>>,
}

#[derive(Debug, Clone, Copy)]
pub struct ProjectBump<'a> {
    pub project: &'a Project,
    /// `None` when nobody will notice the change in this project.
    pub bump: Option<Bump>,
}
