use std::path::Path;

use anyhow::Result;
use polymo_workspace::{Ecosystem, Project, Version};

use crate::{Release, VersionScheme};

/// What a language has to implement for its projects to be released.
pub trait ReleaseEcosystem: Ecosystem {
    /// Writes the new versions, everything in the repo that refers to them, and the lockfile. Gets
    /// only the releases of this ecosystem.
    fn write_versions(&self, root: &Path, releases: &[&Release]) -> Result<()>;

    fn version_scheme(&self) -> &dyn VersionScheme;

    /// Says why a project can't get this version, for ecosystems with rules of their own about it.
    fn find_problem(
        &self,
        _root: &Path,
        _project: &Project,
        _version: &Version,
    ) -> Result<Option<String>> {
        Ok(None)
    }
}
