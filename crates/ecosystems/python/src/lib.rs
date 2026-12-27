//! Python projects in a uv workspace, published to PyPI or another index.

use std::path::Path;

use anyhow::Result;
use polymo_release::{
    Release, VersionScheme,
    interfaces::{Lockfile, ReleaseEcosystem, Target},
};
use polymo_workspace::{Ecosystem, Project};

mod index;
mod lockfile;
mod projects;
mod versions;

pub use index::Index;

#[derive(Default)]
pub struct Python {
    pub index: Index,
}

impl Ecosystem for Python {
    fn id(&self) -> &'static str {
        "python"
    }

    fn find_projects(&self, root: &Path) -> Result<Vec<Project>> {
        projects::find_projects(root)
    }
}

impl ReleaseEcosystem for Python {
    fn write_versions(&self, root: &Path, releases: &[&Release]) -> Result<()> {
        projects::write_versions(root, releases)
    }

    fn versions(&self) -> &dyn VersionScheme {
        &versions::PythonVersions
    }

    fn registry(&self) -> Option<&dyn Target> {
        Some(&self.index)
    }

    fn published_help(&self) -> &'static str {
        "Set `published` to true or false under `[tool.polymo]` in its pyproject.toml."
    }

    fn lockfile(&self) -> Option<&dyn Lockfile> {
        Some(&lockfile::UvLock)
    }
}
