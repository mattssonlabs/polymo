use std::path::{Path, PathBuf};

use anyhow::Result;
use polymo_process::Run;
use polymo_workspace::{Project, ProjectId, Visibility, find_path};
use serde::Deserialize;

use crate::{ID, manifest::read_field};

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
    /// Only there for the code in this repo, so not for a published crate that has the same name as
    /// one of ours.
    path: Option<PathBuf>,
    kind: Option<String>,
}

impl Package {
    pub fn folder(&self) -> &Path {
        self.manifest_path.parent().expect("a manifest should be in a folder")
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
    let find_id = |dependency: &Dependency| {
        let package =
            packages.iter().find(|package| Some(package.folder()) == dependency.path.as_deref());
        // Tests aren't part of what others get
        package
            .filter(|_| dependency.kind.as_deref() != Some("dev"))
            .map(|package| ProjectId::new(ID.clone(), package.name.clone()))
    };
    packages
        .iter()
        .map(|package| {
            let has = |field| {
                Ok::<_, anyhow::Error>(read_field(&package.manifest_path, field)?.is_some())
            };
            let visibility = match &package.publish {
                Some(registries) if registries.is_empty() => Visibility::Private,
                _ => Visibility::Public,
            };
            Ok(Project {
                path: find_path(root, package.folder())?,
                ecosystem: ID.clone(),
                name: package.name.clone(),
                // Cargo says 0.0.0 for a crate without a version
                version: has("version")?.then(|| package.version.clone().into()),
                // Cargo publishes a crate that doesn't say anything
                visibility: has("publish")?.then_some(visibility),
                dependencies: package.dependencies.iter().filter_map(find_id).collect(),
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
        assert_eq!(own.version, Some("0.0.0".into()));
        assert_eq!(own.visibility, Some(Visibility::Private));
        assert_eq!(
            own.dependencies,
            ["polymo-process", "polymo-release", "polymo-toml", "polymo-workspace"]
                .map(|name| ProjectId::new(ID.clone(), name.into()))
                .into()
        );
    }
}
