use anyhow::Result;
use polymo_workspace::Workspace;

use crate::{Change, Note, Problem};

/// Where notes are kept, and in which format.
pub trait NoteStore {
    /// Reads every note. One that can't be read is a problem, and doesn't stop the others.
    fn read<'a>(&self, workspace: &'a Workspace) -> Result<(Vec<Note<'a>>, Vec<Problem>)>;

    /// Returns the new file.
    fn add(&self, workspace: &Workspace, changes: &[Change], text: &str) -> Result<String>;

    /// Called with the notes that a release has used up.
    fn remove(&self, workspace: &Workspace, notes: &[Note]) -> Result<()>;
}
