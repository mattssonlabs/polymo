use std::path::Path;

use anyhow::Result;
use polymo_workspace::{Project, Version};

use super::Target;
use crate::{Release, ValidationIssue, VersionScheme};

/// Releases the projects of one language.
pub trait Releaser {
    /// Writes the new versions, everything in the repo that refers to them, and the lockfile.
    fn write_versions(&self, root: &Path, releases: &[&Release]) -> Result<()>;

    fn version_scheme(&self) -> &dyn VersionScheme;

    /// Whether a project's version is in one of its files. If not, the ledger is the only place.
    fn stores_versions(&self) -> bool {
        true
    }

    /// Where public projects go. `None` when a Git tag is enough.
    fn registry(&self) -> Option<&dyn Target>;

    /// How a project says if it's public or private. `None` when it always does.
    fn visibility_help(&self) -> Option<&'static str>;

    /// Different when the tools of a language expect a certain Git tag.
    fn tag(&self, project: &Project, version: &Version) -> String {
        format!("{}/{}@{version}", project.ecosystem, project.name)
    }

    /// Finds what stops a project from getting its new version.
    fn validate_release(&self, root: &Path, release: &Release) -> Result<Vec<ValidationIssue>>;
}
