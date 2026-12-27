use polymo_workspace::{Project, Version};

use crate::Bump;

/// A project that gets, or got, a new version.
#[derive(Debug, Clone)]
pub struct Release<'a> {
    pub project: &'a Project,
    pub bump: Bump,
    pub version: Version,
    pub tag: String,
    /// From the notes that list this project.
    pub notes: Vec<ReleaseNote>,
}

/// What a note tells the users of one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseNote {
    pub bump: Bump,
    pub text: String,
}
