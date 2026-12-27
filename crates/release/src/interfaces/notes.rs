use anyhow::Result;
use polymo_workspace::Workspace;
use relative_path::RelativePathBuf;

use crate::{Change, ProjectBump, ValidationIssue};

/// Where notes are kept, and in which format.
pub trait NoteStore {
    /// Reads every note. One that can't be read is an issue, and doesn't stop the others.
    fn read<'a>(&self, workspace: &'a Workspace)
    -> Result<(Vec<Change<'a>>, Vec<ValidationIssue>)>;

    /// Returns the new file.
    fn add(
        &self,
        workspace: &Workspace,
        bumps: &[ProjectBump],
        description: &str,
    ) -> Result<RelativePathBuf>;

    fn remove(&self, workspace: &Workspace, changes: &[Change]) -> Result<()>;
}
