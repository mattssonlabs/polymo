use std::path::Path;

use anyhow::Result;
use polymo_release::{
    Release,
    interfaces::{ReleaseEcosystem, Target, TargetContext},
};
use polymo_workspace::{Ecosystem, Project};
use serde::Serialize;
use serde_json::{Value, json};

use crate::ask;

/// A language that Polymo doesn't know. Its script answers four questions:
///
/// | Method | Input | Answer |
/// | --- | --- | --- |
/// | `findProjects` | | A list of `{ path, name, version, published, uses }` |
/// | `writeVersions` | `releases`: a list of `{ project, version }` | Anything |
/// | `isPublished` | `release` | `true` or `false` |
/// | `publish` | `release` | Anything |
///
/// The last two are only asked for projects that are `published`, which is `false` if it's left out.
pub struct ScriptEcosystem {
    id: String,
    registry: ScriptRegistry,
}

struct ScriptRegistry {
    id: String,
    command: Vec<String>,
}

#[derive(Serialize)]
struct ScriptRelease<'a> {
    project: &'a Project,
    version: &'a str,
}

impl<'a> From<&'a Release<'a>> for ScriptRelease<'a> {
    fn from(release: &'a Release) -> Self {
        Self { project: release.project, version: &release.version }
    }
}

impl ScriptEcosystem {
    pub fn new(id: String, command: Vec<String>) -> Self {
        Self { registry: ScriptRegistry { id: format!("{id} registry"), command }, id }
    }
}

impl Ecosystem for ScriptEcosystem {
    fn id(&self) -> &str {
        &self.id
    }

    fn find_projects(&self, root: &Path) -> Result<Vec<Project>> {
        let mut projects: Vec<Project> =
            ask(&self.registry.command, root, "findProjects", json!({}))?;
        for project in &mut projects {
            project.published.get_or_insert(false);
        }
        Ok(projects)
    }
}

impl ReleaseEcosystem for ScriptEcosystem {
    fn write_versions(&self, root: &Path, releases: &[&Release]) -> Result<()> {
        let releases: Vec<_> =
            releases.iter().map(|release| ScriptRelease::from(*release)).collect();
        ask::<Value>(
            &self.registry.command,
            root,
            "writeVersions",
            json!({ "releases": releases }),
        )?;
        Ok(())
    }

    fn registry(&self) -> Option<&dyn Target> {
        Some(&self.registry)
    }
}

impl Target for ScriptRegistry {
    fn id(&self) -> &str {
        &self.id
    }

    fn accepts(&self, project: &Project) -> bool {
        project.is_published()
    }

    fn has(&self, release: &Release, context: &TargetContext) -> Result<bool> {
        let input = json!({ "release": ScriptRelease::from(release) });
        ask(&self.command, context.root, "isPublished", input)
    }

    fn publish(&self, release: &Release, context: &TargetContext) -> Result<()> {
        let input = json!({ "release": ScriptRelease::from(release) });
        ask::<Value>(&self.command, context.root, "publish", input)?;
        Ok(())
    }
}
