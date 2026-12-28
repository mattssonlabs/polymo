use std::path::Path;

use anyhow::Result;
use polymo_release::{
    Release, SemanticVersions, ValidationIssue, VersionScheme, interfaces::Releaser,
};
use polymo_workspace::{Ecosystem, EcosystemId, Project, Version};

mod manifest;
mod metadata;

static ID: EcosystemId = EcosystemId::new("cargo");

pub struct Cargo;

pub struct CargoReleaser;

impl Ecosystem for Cargo {
    fn id(&self) -> &EcosystemId {
        &ID
    }

    fn find_projects(&self, root: &Path) -> Result<Vec<Project>> {
        metadata::find_projects(root)
    }

    fn validate_version(&self, version: &Version) -> Result<()> {
        semver::Version::parse(version.as_str())?;
        Ok(())
    }
}

impl Releaser for CargoReleaser {
    fn write_versions(&self, root: &Path, releases: &[&Release]) -> Result<()> {
        manifest::write_versions(root, releases)
    }

    fn version_scheme(&self) -> &dyn VersionScheme {
        &SemanticVersions
    }

    fn validate_release(&self, root: &Path, release: &Release) -> Result<Vec<ValidationIssue>> {
        manifest::validate_version_field(root, release.project)
    }
}
