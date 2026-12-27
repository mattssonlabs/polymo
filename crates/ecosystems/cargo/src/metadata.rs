use std::path::{Path, PathBuf};

use anyhow::Result;
use polymo_support::Run;
use polymo_workspace::Project;
use serde::Deserialize;

use crate::manifest::read_field;

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
pub struct Package {
    pub name: String,
    version: String,
    pub manifest_path: PathBuf,
    /// The registries it can go to. `None` for any, empty for none.
    pub publish: Option<Vec<String>>,
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
struct Dependency {
    /// Only there when it uses the code in this repo, so not for a published crate that has the
    /// same name as one of ours.
    path: Option<PathBuf>,
    kind: Option<String>,
}

impl Package {
    pub fn folder(&self) -> &Path {
        self.manifest_path.parent().expect("a manifest is in a folder")
    }
}

pub fn read(root: &Path) -> Result<Vec<Package>> {
    if !root.join("Cargo.toml").exists() {
        return Ok(vec![]);
    }
    let args = ["metadata", "--no-deps", "--offline", "--format-version", "1"];
    let output = Run::new("cargo", root).args(args).output()?;
    Ok(serde_json::from_str::<Metadata>(&output)?.packages)
}

pub fn find_projects(root: &Path) -> Result<Vec<Project>> {
    // Cargo answers with the actual folders, also when the root is a link
    let root = &root.canonicalize()?;
    let packages = read(root)?;
    let find_used = |dependency: &Dependency| {
        let used =
            packages.iter().find(|package| Some(package.folder()) == dependency.path.as_deref());
        // Tests aren't part of what others get
        used.filter(|_| dependency.kind.as_deref() != Some("dev")).map(|used| used.name.clone())
    };
    packages
        .iter()
        .map(|package| {
            let has = |field| {
                Ok::<_, anyhow::Error>(read_field(&package.manifest_path, field)?.is_some())
            };
            let is_published =
                package.publish.as_ref().is_none_or(|registries| !registries.is_empty());
            let path = package.folder().strip_prefix(root)?.to_string_lossy().replace('\\', "/");
            Ok(Project {
                path: if path.is_empty() { ".".into() } else { path },
                ecosystem: String::new(),
                name: package.name.clone(),
                // Cargo says 0.0.0 for a crate without a version
                version: has("version")?.then(|| package.version.clone()),
                // Cargo publishes a crate that doesn't say anything
                published: has("publish")?.then_some(is_published),
                uses: package.dependencies.iter().filter_map(find_used).collect(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_projects_of_this_repo() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let projects = find_projects(&root).unwrap();
        let own = projects.iter().find(|project| project.name == env!("CARGO_PKG_NAME")).unwrap();
        assert_eq!(own.path, "crates/ecosystems/cargo");
        assert_eq!(own.version.as_deref(), Some("0.0.0"));
        assert_eq!(own.published, Some(false));
        assert_eq!(own.uses, ["polymo-release", "polymo-support", "polymo-workspace"]);
    }
}
