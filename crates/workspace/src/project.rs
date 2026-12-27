use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Something in the repo with its own manifest, like an app or a library.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    /// Its folder, relative to the root of the repo. `.` for the root itself.
    pub path: String,
    /// The `id` of the ecosystem that found it, which `Workspace::load` fills in.
    #[serde(default)]
    pub ecosystem: String,
    pub name: String,
    /// `None` when the project has no version, and so is never released.
    pub version: Option<String>,
    /// Whether people outside the repo can install it. `None` when it doesn't say.
    #[serde(default)]
    pub published: Option<bool>,
    /// The names of projects in the same ecosystem whose code in this repo ends up in this
    /// project. A project that uses a version from a registry, or only uses the code in its
    /// tests, isn't listed.
    #[serde(default)]
    pub uses: Vec<String>,
}

impl Project {
    /// Identifies it in a repo where several languages have the same name, like `cargo:prices`.
    pub fn key(&self) -> String {
        format!("{}:{}", self.ecosystem, self.name)
    }

    /// A project that doesn't say it is never uploaded by accident.
    pub fn is_published(&self) -> bool {
        self.published == Some(true)
    }

    pub fn folder(&self, root: &Path) -> PathBuf {
        if self.path == "." { root.into() } else { root.join(&self.path) }
    }
}
