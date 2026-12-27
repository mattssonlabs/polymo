use std::path::Path;

use anyhow::Result;
use polymo_workspace::Project;

use super::{Forge, Repository};
use crate::{Format, Release};

/// Somewhere a release goes, like a registry, a git tag or a host. A release that failed halfway is
/// continued by asking every target what it already has, so nothing is remembered in between.
pub trait Target {
    fn id(&self) -> &str;

    fn accepts(&self, _project: &Project) -> bool {
        true
    }

    /// Asks the outside world if this version is there. Must fail when it can't tell, because
    /// `false` leads to publishing.
    fn has(&self, release: &Release, context: &TargetContext) -> Result<bool>;

    /// Never called in a dry run.
    fn publish(&self, release: &Release, context: &TargetContext) -> Result<()>;
}

pub struct TargetContext<'a> {
    pub root: &'a Path,
    /// The commit that is being released.
    pub commit: &'a str,
    pub repository: &'a dyn Repository,
    pub forge: Option<&'a dyn Forge>,
    /// Writes the release notes of a version.
    pub format: &'a dyn Format,
}
