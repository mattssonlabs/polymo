use std::path::Path;

use anyhow::Result;
use polymo_release::{
    Release, SemanticVersions, ValidationIssue, VersionScheme,
    interfaces::{Releaser, Target},
};
use polymo_workspace::{Ecosystem, EcosystemId, Project, Version};
use relative_path::RelativePathBuf;

mod modules;
mod versions;

static ID: EcosystemId = EcosystemId::new("go");

#[derive(Default)]
pub struct Go {
    /// The folders of modules that are public. Go itself has no setting for it.
    pub public: Vec<RelativePathBuf>,
}

/// A Go module is published by its Git tag.
pub struct GoReleaser;

impl Ecosystem for Go {
    fn id(&self) -> &EcosystemId {
        &ID
    }

    fn find_projects(&self, root: &Path) -> Result<Vec<Project>> {
        modules::find_projects(root, &self.public)
    }

    fn validate_version(&self, version: &Version) -> Result<()> {
        semver::Version::parse(version.as_str())?;
        Ok(())
    }
}

impl Releaser for GoReleaser {
    /// Go has no file for versions, and a tag that isn't pushed yet can't be in a lockfile.
    fn write_versions(&self, _root: &Path, _releases: &[&Release]) -> Result<()> {
        Ok(())
    }

    fn version_scheme(&self) -> &dyn VersionScheme {
        &SemanticVersions
    }

    fn stores_versions(&self) -> bool {
        false
    }

    fn tag(&self, project: &Project, version: &Version) -> String {
        format!("{}{version}", versions::tag_prefix(&project.path))
    }

    /// A Git tag is enough for Go.
    fn registry(&self) -> Option<&dyn Target> {
        None
    }

    /// Only the modules in `polymo.toml` are public.
    fn visibility_help(&self) -> Option<&'static str> {
        None
    }

    fn validate_release(&self, root: &Path, release: &Release) -> Result<Vec<ValidationIssue>> {
        let module = modules::read_path(&release.project.path.to_logical_path(root))?;
        let issue = versions::validate_module(&release.project.id(), &module, &release.version);
        Ok(issue.into_iter().collect())
    }
}
