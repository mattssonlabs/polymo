use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use anyhow::Result;
use polymo_workspace::{Ecosystem, Project, Version};

use crate::{Release, SemanticVersions, VersionScheme};

/// What a language has to implement for its projects to be released.
pub trait ReleaseEcosystem: Ecosystem {
    /// Writes the new versions, everything in the repo that refers to them, and the lockfile. Gets
    /// the releases of this ecosystem only.
    fn write_versions(&self, root: &Path, releases: &[&Release]) -> Result<()>;

    fn versions(&self) -> &dyn VersionScheme {
        &SemanticVersions
    }

    /// Says why a project can't get a version yet, for rules that only this ecosystem has.
    fn find_problem(
        &self,
        _root: &Path,
        _project: &Project,
        _version: &Version,
    ) -> Result<Option<String>> {
        Ok(None)
    }

    /// Tells which projects a dependency update reaches, since it doesn't change their own files.
    fn lockfile(&self) -> Option<&dyn Lockfile> {
        None
    }
}

pub trait Lockfile {
    /// Relative to the root of the repo.
    fn path(&self) -> &str;

    /// The exact external dependencies of each project, by the project's name or folder.
    fn read(&self, content: &str) -> Result<BTreeMap<String, BTreeSet<String>>>;
}
