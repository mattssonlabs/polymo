use std::{borrow::Cow, path::Path};

use anyhow::Result;
use derive_more::{Display, From};

use crate::{Project, Version};

/// A language and its package manager. Only has what every part of Polymo needs. A part that needs
/// more adds its own trait.
pub trait Ecosystem: Send + Sync {
    fn id(&self) -> &EcosystemId;

    /// Finds this ecosystem's projects in the repo. Empty when the repo doesn't use it.
    fn find_projects(&self, root: &Path) -> Result<Vec<Project>>;

    /// Fails when a version isn't valid here. Most ecosystems follow <https://semver.org>.
    fn check_version(&self, version: &Version) -> Result<()> {
        semver::Version::parse(version.as_str())?;
        Ok(())
    }
}

/// Which language a project is in, like `cargo`. Not a fixed list, because a repo can add its own.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Display, From)]
#[from(String, &'static str)]
pub struct EcosystemId(Cow<'static, str>);

impl EcosystemId {
    pub const fn new(id: &'static str) -> Self {
        Self(Cow::Borrowed(id))
    }
}
