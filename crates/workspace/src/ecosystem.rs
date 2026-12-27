use std::path::Path;

use anyhow::Result;

use crate::Project;

/// A language and its package manager. Every part of Polymo needs to find projects. What only one
/// part needs is added in that part, like `ReleaseEcosystem`.
pub trait Ecosystem: Send + Sync {
    fn id(&self) -> &str;

    /// Finds this ecosystem's projects in the repo. Empty when the repo doesn't use it.
    fn find_projects(&self, root: &Path) -> Result<Vec<Project>>;
}
