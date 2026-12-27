use polymo_workspace::{Project, Version};
use serde::{Deserialize, Serialize};

use crate::Bump;

#[derive(Debug, Clone)]
pub struct Release<'a> {
    pub project: &'a Project,
    pub bump: Bump,
    pub version: Version,
    pub tag: String,
    /// Empty when there is nothing to tell the users.
    pub notes: Vec<ReleaseNote>,
}

/// The part of a change that goes to one project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseNote {
    pub bump: Bump,
    pub description: String,
}
