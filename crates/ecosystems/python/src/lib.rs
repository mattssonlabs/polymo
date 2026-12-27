use std::path::Path;

use anyhow::Result;
use polymo_release::{
    Release, ValidationIssue, VersionScheme,
    interfaces::{Releaser, Target},
};
use polymo_workspace::{Ecosystem, EcosystemId, Project, Version};

mod index;
mod projects;
mod versions;

pub use index::Index;

static ID: EcosystemId = EcosystemId::new("python");

/// Python projects in a uv workspace.
pub struct Python;

pub struct PythonReleaser {
    pub index: Index,
}

impl Ecosystem for Python {
    fn id(&self) -> &EcosystemId {
        &ID
    }

    fn find_projects(&self, root: &Path) -> Result<Vec<Project>> {
        projects::find_projects(root)
    }

    fn validate_version(&self, version: &Version) -> Result<()> {
        versions::parse(version).map(drop)
    }
}

impl Releaser for PythonReleaser {
    fn write_versions(&self, root: &Path, releases: &[&Release]) -> Result<()> {
        projects::write_versions(root, releases)
    }

    fn version_scheme(&self) -> &dyn VersionScheme {
        &versions::PythonVersions
    }

    fn registry(&self) -> Option<&dyn Target> {
        Some(&self.index)
    }

    fn visibility_help(&self) -> Option<&'static str> {
        Some(
            "Set `visibility` to \"public\" or \"private\" under `[tool.polymo]` in its pyproject.toml.",
        )
    }

    fn validate_release(&self, _root: &Path, _release: &Release) -> Result<Vec<ValidationIssue>> {
        Ok(vec![])
    }
}
