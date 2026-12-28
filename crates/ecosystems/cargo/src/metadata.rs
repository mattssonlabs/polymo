use std::path::Path;

use anyhow::Result;
use cargo_metadata::{Dependency, DependencyKind, MetadataCommand, Package};
use polymo_workspace::{Project, ProjectId, Visibility, get_relative_path};

use crate::{ID, manifest::read_field};

pub fn read(root: &Path) -> Result<Vec<Package>> {
    if !root.join("Cargo.toml").exists() {
        return Ok(vec![]);
    }
    let mut command = MetadataCommand::new();
    command.current_dir(root).no_deps().other_options(["--offline".into()]);
    Ok(command.exec()?.packages)
}

pub fn get_folder(package: &Package) -> &Path {
    package.manifest_path.parent().expect("a manifest should be in a folder").as_std_path()
}

pub fn find_projects(root: &Path) -> Result<Vec<Project>> {
    // Cargo answers with the actual folders, also when the root is a link
    let root = &root.canonicalize()?;
    let packages = read(root)?;
    let find_id = |dependency: &Dependency| {
        // Tests aren't part of what others get
        if dependency.kind == DependencyKind::Development {
            return None;
        }
        // Only there for the code in this repo, so not for a published crate that has the same name
        // as one of ours
        let folder = dependency.path.as_ref()?;
        let package = packages.iter().find(|package| get_folder(package) == folder)?;
        Some(ProjectId::new(ID.clone(), package.name.to_string()))
    };
    packages
        .iter()
        .map(|package| {
            let has = |field| {
                Ok::<_, anyhow::Error>(
                    read_field(package.manifest_path.as_std_path(), field)?.is_some(),
                )
            };
            let visibility = match &package.publish {
                Some(registries) if registries.is_empty() => Visibility::Private,
                _ => Visibility::Public,
            };
            Ok(Project {
                path: get_relative_path(root, get_folder(package))?,
                ecosystem: ID.clone(),
                name: package.name.to_string(),
                // Cargo says 0.0.0 for a crate without a version
                version: has("version")?.then(|| package.version.to_string().into()),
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
