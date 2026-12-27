use derive_more::{Display, From};
use relative_path::RelativePathBuf;

use crate::EcosystemId;

/// Something in the repo with its own manifest, like an app or a library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub ecosystem: EcosystemId,
    /// Another language can have a project with the same name.
    pub name: String,
    /// From the root of the repo. `.` for the root itself.
    pub path: RelativePathBuf,
    pub version: Option<Version>,
    /// `None` when its manifest doesn't say.
    pub visibility: Option<Visibility>,
    /// Only projects in this repo that its manifest lists, and not for tests alone.
    /// [`crate::Workspace::dependencies_of`] also has the ones that no manifest lists.
    pub dependencies: Vec<ProjectId>,
}

impl Project {
    pub fn id(&self) -> ProjectId {
        ProjectId::new(self.ecosystem.clone(), self.name.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Display)]
#[display("{ecosystem}:{name}")]
pub struct ProjectId {
    ecosystem: EcosystemId,
    name: String,
}

impl ProjectId {
    pub fn new(ecosystem: EcosystemId, name: String) -> Self {
        Self { ecosystem, name }
    }
}

/// Can't be compared with `<`, because languages have different rules for which one is newer.
#[derive(Debug, Clone, PartialEq, Eq, Display, From)]
#[from(String, &str)]
pub struct Version(String);

impl Version {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Public,
    Private,
}
