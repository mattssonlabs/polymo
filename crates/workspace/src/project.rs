use std::{
    cmp::Ordering,
    path::{Path, PathBuf},
};

use derive_more::{Display, From};
use relative_path::RelativePathBuf;

use crate::EcosystemId;

/// Something in the repo with its own manifest, like an app or a library.
#[derive(Debug, Clone)]
pub struct Project {
    /// Its folder, from the root of the repo. `.` for the root itself.
    pub path: RelativePathBuf,
    pub ecosystem: EcosystemId,
    pub name: ProjectName,
    /// `None` when the project has no version, and so is never released.
    pub version: Option<Version>,
    /// `None` when its manifest doesn't say. Most languages publish it then.
    pub visibility: Option<Visibility>,
    /// The projects in the same ecosystem whose code in this repo ends up in this project. One
    /// that's installed from a registry, or only used in tests, isn't listed.
    pub uses: Vec<ProjectName>,
}

impl Project {
    pub fn id(&self) -> ProjectId {
        ProjectId { ecosystem: self.ecosystem.clone(), name: self.name.clone() }
    }

    /// A project that doesn't say it is never uploaded by accident.
    pub fn is_public(&self) -> bool {
        self.visibility == Some(Visibility::Public)
    }

    pub fn folder(&self, root: &Path) -> PathBuf {
        self.path.to_logical_path(root)
    }

    /// What tells it apart from other projects in the repo, and what they're sorted by.
    fn identity(&self) -> (&RelativePathBuf, &EcosystemId, &ProjectName) {
        (&self.path, &self.ecosystem, &self.name)
    }
}

impl Ord for Project {
    fn cmp(&self, other: &Self) -> Ordering {
        self.identity().cmp(&other.identity())
    }
}

impl PartialOrd for Project {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Project {
    fn eq(&self, other: &Self) -> bool {
        self.identity() == other.identity()
    }
}

impl Eq for Project {}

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
    pub ecosystem: EcosystemId,
    pub name: ProjectName,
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
    /// Goes to a registry, for people outside the repo. That can also be a company's own registry.
    Public,
    /// Only used in the repo, like an app.
    Private,
}
