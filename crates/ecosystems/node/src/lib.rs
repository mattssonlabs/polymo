use std::path::Path;

use anyhow::Result;
use polymo_release::{
    Release, SemanticVersions, ValidationIssue, VersionScheme,
    interfaces::{Releaser, Target},
};
use polymo_workspace::{Ecosystem, EcosystemId, Project, Version};

mod manifest;
mod registry;
mod workspace;

static ID: EcosystemId = EcosystemId::new("node");

/// JavaScript and TypeScript projects in a pnpm workspace.
pub struct Node;

/// Publishes to npm.
pub struct NodeReleaser;

impl Ecosystem for Node {
    fn id(&self) -> &EcosystemId {
        &ID
    }

    fn find_projects(&self, root: &Path) -> Result<Vec<Project>> {
        workspace::find_projects(root)
    }

    fn validate_version(&self, version: &Version) -> Result<()> {
        semver::Version::parse(version.as_str())?;
        Ok(())
    }
}

impl Releaser for NodeReleaser {
    fn write_versions(&self, root: &Path, releases: &[&Release]) -> Result<()> {
        manifest::write_versions(root, releases)
    }

    fn version_scheme(&self) -> &dyn VersionScheme {
        &SemanticVersions
    }

    fn registry(&self) -> Option<&dyn Target> {
        Some(&registry::Npm)
    }

    fn visibility_help(&self) -> Option<&'static str> {
        Some("Set `private` to true or false in its package.json.")
    }

    fn validate_release(&self, _root: &Path, _release: &Release) -> Result<Vec<ValidationIssue>> {
        Ok(vec![])
    }
}
