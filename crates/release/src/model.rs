use polymo_workspace::{Project, Version};
use relative_path::RelativePathBuf;

use crate::Bump;

/// A file that says what a pull request changes, and for whom.
#[derive(Debug, Clone)]
pub struct Note<'a> {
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

/// A project that gets, or got, a new version.
#[derive(Debug, Clone)]
pub struct Release<'a> {
    pub project: &'a Project,
    pub bump: Bump,
    pub version: Version,
    pub tag: String,
    /// The texts of the notes that list this project.
    pub texts: Vec<Text>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    pub bump: Bump,
    pub text: String,
}

/// Something that people have to fix, unlike a bug or a program that fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub message: String,
    /// What to do about it.
    pub help: String,
}

impl Problem {
    pub fn new(message: impl Into<String>, help: impl Into<String>) -> Self {
        Self { message: message.into(), help: help.into() }
    }
}
