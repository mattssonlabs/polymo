use std::path::Path;

use anyhow::Result;
use polymo_release::{
    Release, SemanticVersions, ValidationIssue, VersionScheme,
    interfaces::{Releaser, Target, TargetContext},
};
use polymo_workspace::{Ecosystem, EcosystemId, Project, ProjectId, Version, Visibility};
use relative_path::RelativePathBuf;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::ask;

/// A language that Polymo doesn't know. Its script answers four questions:
///
/// | Method | Input | Answer |
/// | --- | --- | --- |
/// | `findProjects` | | A list of `{ path, name, version, visibility, dependencies }` |
/// | `writeVersions` | `releases`: a list of `{ project, version }` | Anything |
/// | `isPublished` | `release` | `true` or `false` |
/// | `publish` | `release` | Anything |
///
/// The last two are only asked for projects that are `public`. A project that leaves out its
/// `visibility` is `private`.
pub struct ScriptEcosystem {
    pub id: EcosystemId,
    pub command: Vec<String>,
}

pub struct ScriptReleaser {
    registry: ScriptRegistry,
}

struct ScriptRegistry {
    id: String,
    command: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScriptProject {
    path: RelativePathBuf,
    name: String,
    version: Option<Version>,
    #[serde(default = "private")]
    visibility: Visibility,
    #[serde(default)]
    /// The names of other projects in this language.
    dependencies: Vec<String>,
}

fn private() -> Visibility {
    Visibility::Private
}

#[derive(Serialize)]
struct ScriptRelease<'a> {
    project: &'a Project,
    version: &'a Version,
}

impl<'a> From<&'a Release<'a>> for ScriptRelease<'a> {
    fn from(release: &'a Release) -> Self {
        Self { project: release.project, version: &release.version }
    }
}

impl ScriptReleaser {
    pub fn new(id: &EcosystemId, command: Vec<String>) -> Self {
        Self { registry: ScriptRegistry { id: format!("{id} registry"), command } }
    }
}

impl Ecosystem for ScriptEcosystem {
    fn id(&self) -> &EcosystemId {
        &self.id
    }

    fn find_projects(&self, root: &Path) -> Result<Vec<Project>> {
        let projects: Vec<ScriptProject> = ask(&self.command, root, "findProjects", json!({}))?;
        let to_project =
            |ScriptProject { path, name, version, visibility, dependencies }| Project {
                path,
                ecosystem: self.id.clone(),
                name,
                version,
                visibility: Some(visibility),
                dependencies: dependencies
                    .into_iter()
                    .map(|name| ProjectId::new(self.id.clone(), name))
                    .collect(),
            };
        Ok(projects.into_iter().map(to_project).collect())
    }

    fn validate_version(&self, version: &Version) -> Result<()> {
        semver::Version::parse(version.as_str())?;
        Ok(())
    }
}

impl Releaser for ScriptReleaser {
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

    fn version_scheme(&self) -> &dyn VersionScheme {
        &SemanticVersions
    }

    fn registry(&self) -> Option<&dyn Target> {
        Some(&self.registry)
    }

    fn visibility_help(&self) -> Option<&'static str> {
        None
    }

    fn validate_release(&self, _root: &Path, _release: &Release) -> Result<Vec<ValidationIssue>> {
        Ok(vec![])
    }
}

impl Target for ScriptRegistry {
    fn id(&self) -> &str {
        &self.id
    }

    fn accepts(&self, project: &Project) -> bool {
        project.visibility == Some(Visibility::Public)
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
