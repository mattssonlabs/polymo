//! Go modules, which are published by tagging them.

use std::path::Path;

use anyhow::Result;
use polymo_release::{Release, interfaces::ReleaseEcosystem};
use polymo_workspace::{Ecosystem, Project};

mod modules;
mod versions;

#[derive(Default)]
pub struct Go {
    /// The folders of modules that people outside the repo use. Go itself has no setting for it.
    pub published: Vec<String>,
}

impl Ecosystem for Go {
    fn id(&self) -> &'static str {
        "go"
    }

    fn find_projects(&self, root: &Path) -> Result<Vec<Project>> {
        modules::find_projects(root, &self.published)
    }
}

impl ReleaseEcosystem for Go {
    /// Go has no file for versions, and a tag that isn't pushed yet can't be in a lockfile.
    fn write_versions(&self, _root: &Path, _releases: &[&Release]) -> Result<()> {
        Ok(())
    }

    fn stores_versions(&self) -> bool {
        false
    }

    fn tag(&self, project: &Project, version: &str) -> String {
        format!("{}{version}", versions::tag_prefix(&project.path))
    }

    fn find_problem(
        &self,
        root: &Path,
        project: &Project,
        version: &str,
    ) -> Result<Option<String>> {
        let module = modules::read_path(&project.folder(root))?;
        Ok(versions::find_problem(&project.name, &module, version))
    }
}
