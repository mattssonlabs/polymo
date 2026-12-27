//! Rust projects in a Cargo workspace.

use std::path::Path;

use anyhow::Result;
use polymo_release::{
    Release,
    interfaces::{Lockfile, ReleaseEcosystem},
};
use polymo_workspace::{Ecosystem, Project};

mod lockfile;
mod manifest;
mod metadata;

pub struct Cargo;

impl Ecosystem for Cargo {
    fn id(&self) -> &'static str {
        "cargo"
    }

    fn find_projects(&self, root: &Path) -> Result<Vec<Project>> {
        metadata::find_projects(root)
    }
}

impl ReleaseEcosystem for Cargo {
    fn write_versions(&self, root: &Path, releases: &[&Release]) -> Result<()> {
        manifest::write_versions(root, releases)
    }

    fn find_problem(
        &self,
        root: &Path,
        project: &Project,
        _version: &str,
    ) -> Result<Option<String>> {
        manifest::find_problem(root, project)
    }

    fn lockfile(&self) -> Option<&dyn Lockfile> {
        Some(&lockfile::CargoLock)
    }
}
