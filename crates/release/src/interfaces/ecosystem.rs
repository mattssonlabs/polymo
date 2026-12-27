use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use anyhow::Result;
use polymo_workspace::{Ecosystem, Project};

use super::Target;
use crate::{Release, SemanticVersions, VersionScheme};

/// What a language has to implement for its projects to be released.
pub trait ReleaseEcosystem: Ecosystem {
    /// Writes the new versions, everything in the repo that refers to them, and the lockfile. Gets
    /// the releases of this ecosystem only.
    fn write_versions(&self, root: &Path, releases: &[&Release]) -> Result<()>;

    fn versions(&self) -> &dyn VersionScheme {
        &SemanticVersions
    }

    /// Whether a project's version is in one of its files. If not, the ledger is the only place.
    fn stores_versions(&self) -> bool {
        true
    }

    /// The registry that published projects go to, if it isn't the git tag itself.
    fn registry(&self) -> Option<&dyn Target> {
        None
    }

    /// How a project says if it's published, for when it doesn't. Only for ecosystems that find
    /// projects where `published` is `None`.
    fn published_help(&self) -> &'static str {
        ""
    }

    /// The git tag of a version, for when tools in this ecosystem expect a certain one.
    fn tag(&self, project: &Project, version: &str) -> String {
        format!("{}@{version}", project.name)
    }

    /// Says why a project can't get a version yet, for rules that only this ecosystem has.
    fn find_problem(
        &self,
        _root: &Path,
        _project: &Project,
        _version: &str,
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
