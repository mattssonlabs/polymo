use std::{
    fmt,
    ops::Deref,
    path::{Path, PathBuf},
};

/// Something in the repo with its own manifest, like an app or a library.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Project {
    /// Its folder, relative to the root of the repo. `.` for the root itself.
    pub path: String,
    /// The `id` of the ecosystem that found it, which `Workspace::load` fills in.
    pub ecosystem: String,
    pub name: ProjectName,
    /// `None` when the project has no version, and so is never released.
    pub version: Option<String>,
    /// `None` when its manifest doesn't say. Most languages publish it then.
    pub visibility: Option<Visibility>,
    /// The projects in the same ecosystem whose code in this repo ends up in this project. One
    /// that's installed from a registry, or only used in tests, isn't listed.
    pub uses: Vec<ProjectName>,
}

impl Project {
    /// Identifies it in a repo where several languages have the same name, like `cargo:prices`.
    pub fn key(&self) -> String {
        format!("{}:{}", self.ecosystem, self.name)
    }

    /// A project that doesn't say it is never uploaded by accident.
    pub fn is_public(&self) -> bool {
        self.visibility == Some(Visibility::Public)
    }

    pub fn folder(&self, root: &Path) -> PathBuf {
        if self.path == "." { root.into() } else { root.join(&self.path) }
    }
}

/// What a language calls a project, like `@workspace/web`. Another language can have a project with
/// the same name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProjectName(String);

impl<T: Into<String>> From<T> for ProjectName {
    fn from(name: T) -> Self {
        Self(name.into())
    }
}

impl Deref for ProjectName {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProjectName {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Visibility {
    /// Goes to a registry, for people outside the repo. That can also be a company's own registry.
    Public,
    /// Only used in the repo, like an app.
    Private,
}
