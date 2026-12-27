use std::path::Path;

use anyhow::Result;

use crate::{Problem, Release, VersionScheme};

/// What a language has to implement for its projects to be released.
pub trait ReleaseEcosystem {
    /// Writes the new versions, everything in the repo that refers to them, and the lockfile. Gets
    /// only the releases of this ecosystem.
    fn write_versions(&self, root: &Path, releases: &[&Release]) -> Result<()>;

    fn version_scheme(&self) -> &dyn VersionScheme;

    /// Finds what stops a project from getting its new version, for languages with rules of their own
    /// about that.
    fn validate_release(&self, root: &Path, release: &Release) -> Result<Vec<Problem>>;
}
