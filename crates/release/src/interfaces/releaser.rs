use std::path::Path;

use anyhow::Result;

use super::Target;
use crate::{Release, ValidationIssue, VersionScheme};

/// Releases the projects of one language.
pub trait Releaser {
    /// Writes the new versions, everything in the repo that refers to them, and the lockfile.
    fn write_versions(&self, root: &Path, releases: &[&Release]) -> Result<()>;

    fn version_scheme(&self) -> &dyn VersionScheme;

    /// Where public projects go.
    fn registry(&self) -> Option<&dyn Target>;

    /// How a project says if it's public or private. `None` when it always does.
    fn visibility_help(&self) -> Option<&'static str>;

    /// Finds what stops a project from getting its new version.
    fn validate_release(&self, root: &Path, release: &Release) -> Result<Vec<ValidationIssue>>;
}
