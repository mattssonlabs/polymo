use std::{borrow::Cow, path::Path};

use anyhow::Result;
use derive_more::{Display, From};

use crate::{Project, Version};

/// A language and its package manager. A part that needs more than this adds its own trait.
pub trait Ecosystem: Send + Sync {
    fn id(&self) -> &EcosystemId;

    /// Empty when the repo doesn't use this ecosystem.
    fn find_projects(&self, root: &Path) -> Result<Vec<Project>>;

    fn validate_version(&self, version: &Version) -> Result<()>;
}

/// Not a fixed list, because a repo can add its own.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Display, From)]
#[from(String, &'static str)]
pub struct EcosystemId(Cow<'static, str>);

impl EcosystemId {
    pub const fn new(id: &'static str) -> Self {
        Self(Cow::Borrowed(id))
    }
}
