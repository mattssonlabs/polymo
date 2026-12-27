use derive_more::{Display, From};
use relative_path::RelativePathBuf;

use crate::EcosystemId;

/// Something in the repo with its own manifest, like an app or a library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub ecosystem: EcosystemId,
    pub name: ProjectName,
    /// Its folder, from the root of the repo. `.` for the root itself.
    pub path: RelativePathBuf,
    /// `None` when the project has no version.
    pub version: Option<Version>,
    /// `None` when its manifest doesn't say.
    pub visibility: Option<Visibility>,
    /// Only other projects in the repo. Leaves out the ones that only its tests need.
    pub dependencies: Vec<ProjectId>,
}

impl Project {
    pub fn id(&self) -> ProjectId {
        ProjectId::new(self.ecosystem.clone(), self.name.clone())
    }
}

/// What a language calls a project, like `@workspace/web`. Another language can have a project with
/// the same name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Display, From)]
#[from(String, &str)]
pub struct ProjectName(String);

impl ProjectName {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Only one project in the repo has it. Written like `cargo:prices`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Display)]
#[display("{ecosystem}:{name}")]
pub struct ProjectId {
    ecosystem: EcosystemId,
    name: ProjectName,
}

impl ProjectId {
    pub fn new(ecosystem: EcosystemId, name: ProjectName) -> Self {
        Self { ecosystem, name }
    }
}

/// A version as its language writes it. Languages have different rules for the parts and for which
/// one is newer, so it can't be compared with `<` here.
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
    /// For people outside the repo too, like a library in a registry.
    Public,
    /// Only used in the repo, like an app.
    Private,
}
