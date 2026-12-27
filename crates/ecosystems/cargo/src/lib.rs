//! Rust projects in a Cargo workspace, published to crates.io.

use std::path::Path;

use anyhow::Result;
use polymo_release::{
    Release,
    interfaces::{Lockfile, ReleaseEcosystem, Target},
};
use polymo_workspace::{Ecosystem, Project};

mod lockfile;
mod manifest;
mod metadata;
mod registry;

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

    fn registry(&self) -> Option<&dyn Target> {
        Some(&registry::CratesIo)
    }

    fn published_help(&self) -> &'static str {
        "Set `publish` to true or false in its Cargo.toml."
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
