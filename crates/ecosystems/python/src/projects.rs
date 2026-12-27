use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use anyhow::{Context, Result};
use polymo_release::Release;
use polymo_support::{
    Run,
    manifest::{edit_toml, replace_text},
};
use polymo_workspace::{Project, ProjectId, Visibility, find_path};
use serde::Deserialize;

use crate::ID;

#[derive(Default, Deserialize)]
#[serde(default)]
struct Manifest {
    project: Option<Metadata>,
    tool: Tool,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Metadata {
    name: String,
    version: Option<String>,
    #[serde(default)]
    classifiers: Vec<String>,
    #[serde(default)]
    dependencies: Vec<String>,
    #[serde(default)]
    optional_dependencies: BTreeMap<String, Vec<String>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Tool {
    uv: Uv,
    polymo: Polymo,
}

/// Python has no setting that says a project is public, only one that says it's private.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Polymo {
    visibility: Option<Visibility>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Uv {
    sources: BTreeMap<String, Sources>,
}

/// A dependency can come from several places, for example on different systems.
#[derive(Deserialize)]
#[serde(untagged)]
enum Sources {
    One(Source),
    Several(Vec<Source>),
}

#[derive(Deserialize)]
struct Source {
    #[serde(default)]
    workspace: bool,
}

impl Sources {
    fn is_local(&self) -> bool {
        match self {
            Self::One(source) => source.workspace,
            Self::Several(sources) => sources.iter().any(|source| source.workspace),
        }
    }
}

impl Manifest {
    fn read(folder: &Path) -> Result<Self> {
        let file = folder.join("pyproject.toml");
        let read = || Ok::<_, anyhow::Error>(toml::from_str(&fs::read_to_string(&file)?)?);
        read().with_context(|| format!("Can't read {}", file.display()))
    }

    fn local_sources(&self) -> BTreeSet<String> {
        let sources = self.tool.uv.sources.iter().filter(|(_, source)| source.is_local());
        sources.map(|(name, _)| normalize_name(name)).collect()
    }
}

/// Python treats `My_Package` and `my-package` as the same name.
fn normalize_name(name: &str) -> String {
    let parts = name.split(['-', '_', '.']).filter(|part| !part.is_empty());
    parts.collect::<Vec<_>>().join("-").to_lowercase()
}

/// Gets the name from a dependency like `pydates[fast]>=1.0`.
fn get_name(dependency: &str) -> String {
    let is_end = |character: char| !character.is_alphanumeric() && !"-_.".contains(character);
    normalize_name(dependency.split(is_end).next().unwrap_or_default())
}

pub fn find_projects(root: &Path) -> Result<Vec<Project>> {
    if !root.join("pyproject.toml").exists() {
        return Ok(vec![]);
    }
    // uv answers with the actual folders, also when the root is a link
    let root = &root.canonicalize()?;
    let shared = Manifest::read(root)?.local_sources();
    let folders = Run::new("uv", root).args(["workspace", "list", "--paths"]).output()?;
    let mut projects = vec![];
    for folder in folders.lines().map(Path::new) {
        let manifest = Manifest::read(folder)?;
        let mut local = manifest.local_sources();
        local.extend(shared.iter().cloned());
        let Some(project) = manifest.project else { continue };
        // The official way to keep a project off PyPI, which refuses it
        let is_private = project.classifiers.iter().any(|name| name.starts_with("Private ::"));
        let optional = project.optional_dependencies.values().flatten();
        let dependencies = project.dependencies.iter().chain(optional).map(|text| get_name(text));
        projects.push(Project {
            path: find_path(root, folder)?,
            ecosystem: ID.clone(),
            name: normalize_name(&project.name),
            dependencies: dependencies
                .filter(|name| local.contains(name))
                .map(|name| ProjectId::new(ID.clone(), name))
                .collect(),
            version: project.version.map(Into::into),
            visibility: if is_private {
                Some(Visibility::Private)
            } else {
                manifest.tool.polymo.visibility
            },
        });
    }
    Ok(projects)
}

pub fn write_versions(root: &Path, releases: &[&Release]) -> Result<()> {
    for release in releases {
        edit_toml(
            &release.project.path.to_logical_path(root).join("pyproject.toml"),
            |manifest| {
                let project = manifest.get_mut("project");
                replace_text(
                    project.and_then(|project| project.get_mut("version")),
                    release.version.as_str(),
                );
            },
        )?;
    }
    if !root.join("uv.lock").exists() {
        return Ok(());
    }
    // Keeps the versions of everything else. Doesn't need the internet if uv has seen them.
    let lock = || Run::new("uv", root).args(["lock"]);
    lock().args(["--offline"]).output().or_else(|_| lock().output())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_names() {
        assert_eq!(get_name("My_Dates[fast]>=1.0; python_version > '3'"), "my-dates");
        assert_eq!(get_name("pydates"), "pydates");
    }
}
