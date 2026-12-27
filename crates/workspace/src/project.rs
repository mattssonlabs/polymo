use std::{collections::BTreeSet, path::Path};

use derive_more::{Display, From};
use relative_path::RelativePathBuf;
use serde::{Deserialize, Serialize, Serializer};

use crate::EcosystemId;

/// Something in the repo with its own manifest, like an app or a library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Project {
    pub ecosystem: EcosystemId,
    /// Another language can have a project with the same name.
    pub name: String,
    /// From the root of the repo. `.` for the root itself.
    pub path: RelativePathBuf,
    pub version: Option<Version>,
    /// `None` when its manifest doesn't say.
    pub visibility: Option<Visibility>,
    /// Only direct ones in this repo, and not the ones that only its tests need.
    pub dependencies: BTreeSet<ProjectId>,
}

impl Project {
    pub fn id(&self) -> ProjectId {
        ProjectId::new(self.ecosystem.clone(), self.name.clone())
    }
}

/// The path of a folder in the repo, as [`Project::path`] has it. Fails if it's somewhere else.
pub fn find_path(root: &Path, folder: &Path) -> anyhow::Result<RelativePathBuf> {
    let path = RelativePathBuf::from_path(folder.strip_prefix(root)?)?;
    Ok(if path.as_str().is_empty() { ".".into() } else { path })
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Display)]
#[display("{ecosystem}:{name}")]
pub struct ProjectId {
    ecosystem: EcosystemId,
    name: String,
}

impl ProjectId {
    pub fn new(ecosystem: EcosystemId, name: String) -> Self {
        Self { ecosystem, name }
    }
}

impl Serialize for ProjectId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// Can't be compared with `<`, because languages have different rules for which one is newer.
#[derive(Debug, Clone, PartialEq, Eq, Display, From, Serialize, Deserialize)]
#[from(String, &str)]
pub struct Version(String);

impl Version {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    Public,
    Private,
}
