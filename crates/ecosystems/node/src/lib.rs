//! JavaScript and TypeScript projects in a pnpm workspace, published to npm.

use std::path::Path;

use anyhow::Result;
use polymo_release::{
    Release,
    interfaces::{Lockfile, ReleaseEcosystem, Target},
};
use polymo_workspace::{Ecosystem, Project};

mod lockfile;
mod manifest;
mod registry;
mod workspace;

pub struct Node;

impl Ecosystem for Node {
    fn id(&self) -> &'static str {
        "node"
    }

    fn find_projects(&self, root: &Path) -> Result<Vec<Project>> {
        workspace::find_projects(root)
    }
}

impl ReleaseEcosystem for Node {
    fn write_versions(&self, root: &Path, releases: &[&Release]) -> Result<()> {
        manifest::write_versions(root, releases)
    }

    fn registry(&self) -> Option<&dyn Target> {
        Some(&registry::Npm)
    }

    fn published_help(&self) -> &'static str {
        "Set `private` to true or false in its package.json."
    }

    fn lockfile(&self) -> Option<&dyn Lockfile> {
        Some(&lockfile::PnpmLock)
    }
}
