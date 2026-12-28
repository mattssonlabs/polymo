use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use polymo_process::Run;
use polymo_release::{Release, ValidationIssue};
use polymo_toml::{edit_toml, replace_text};
use polymo_workspace::{Project, Version};
use relative_path::RelativePath;
use toml_edit::{DocumentMut, Item, Table, TableLike};

use crate::metadata;

/// Reads the `[package]` part of a crate's Cargo.toml.
pub fn read_package_table(folder: &Path) -> Result<Table> {
    let file = folder.join("Cargo.toml");
    let mut document: DocumentMut = fs::read_to_string(&file)?.parse()?;
    let package = document.remove("package").and_then(|package| package.into_table().ok());
    package.with_context(|| format!("{} has no [package]", file.display()))
}

/// A version that's shared with other crates can't be changed for one of them.
pub fn validate_version_field(root: &Path, project: &Project) -> Result<Vec<ValidationIssue>> {
    let package = read_package_table(&project.path.to_logical_path(root))?;
    if package.get("version").is_none_or(Item::is_str) {
        return Ok(vec![]);
    }
    let message = format!("{} shares its version with other crates.", project.id());
    let help = format!("Give it its own `version` in {}/Cargo.toml.", project.path);
    Ok(vec![ValidationIssue::new(message).with_help(help)])
}

pub fn write_versions(root: &Path, releases: &[&Release]) -> Result<()> {
    // Cargo answers with the actual folders, also when the root is a link
    let root = &root.canonicalize()?;
    let versions = releases
        .iter()
        .map(|release| (release.project.path.to_logical_path(root), &release.version))
        .collect();
    let packages = metadata::read(root)?;
    let mut folders: BTreeSet<_> = packages.iter().map(metadata::get_folder).collect();
    folders.insert(root);
    for folder in folders {
        let manifest = folder.join("Cargo.toml");
        edit_toml(&manifest, |manifest| update_manifest(manifest, folder, &versions))?;
    }
    update_lockfile(root)
}

/// Only changes the crates in this repo.
fn update_lockfile(root: &Path) -> Result<()> {
    if !root.join("Cargo.lock").exists() {
        return Ok(());
    }
    let update = || Run::new("cargo", root).args(["update", "--workspace"]);
    // Doesn't need the internet if Cargo has seen the other crates
    update().args(["--offline"]).output().or_else(|_| update().output())?;
    Ok(())
}

/// Changes a crate's own version, and the ones next to a `path` of another crate.
fn update_manifest(
    manifest: &mut DocumentMut,
    folder: &Path,
    versions: &BTreeMap<PathBuf, &Version>,
) {
    if let Some(version) = versions.get(folder) {
        let package = manifest.get_mut("package");
        replace_text(package.and_then(|package| package.get_mut("version")), version.as_str());
    }
    update_dependencies(manifest.as_table_mut(), folder, versions);
    if let Some(workspace) = manifest.get_mut("workspace").and_then(Item::as_table_like_mut) {
        update_dependencies(workspace, folder, versions);
    }
    let targets = manifest.get_mut("target").and_then(Item::as_table_like_mut);
    for (_, target) in targets.into_iter().flat_map(TableLike::iter_mut) {
        if let Some(target) = target.as_table_like_mut() {
            update_dependencies(target, folder, versions);
        }
    }
}

fn update_dependencies(
    table: &mut dyn TableLike,
    folder: &Path,
    versions: &BTreeMap<PathBuf, &Version>,
) {
    for field in ["dependencies", "dev-dependencies", "build-dependencies"] {
        let dependencies = table.get_mut(field).and_then(Item::as_table_like_mut);
        for (_, dependency) in dependencies.into_iter().flat_map(TableLike::iter_mut) {
            let Some(dependency) = dependency.as_table_like_mut() else { continue };
            let path = dependency.get("path").and_then(Item::as_str);
            let new = path
                .and_then(|path| versions.get(&RelativePath::new(path).to_logical_path(folder)));
            let old = dependency.get("version").and_then(Item::as_str);
            if let (Some(version), Some(old)) = (new, old) {
                let operator =
                    &old[..old.len() - old.trim_start_matches(['=', '^', '~', ' ']).len()];
                let new = format!("{operator}{version}");
                replace_text(dependency.get_mut("version"), &new);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_comments_and_published_versions() {
        let manifest = r#"[package]
name = "api" # The API
version = "1.0.0" # Written by Polymo

[dependencies]
prices = { path = "../../packages/prices", version = "^1.0" } # Ours
itoa = "1.0"

[target.'cfg(unix)'.dependencies.dates]
path = "../../packages/dates"
version = "1.0"
"#;
        let versions = [
            ("/repo/apps/api", Version::from("1.0.1")),
            ("/repo/packages/prices", Version::from("2.0.0")),
            ("/repo/packages/dates", Version::from("3.0.0")),
            ("/repo/packages/itoa", Version::from("4.0.0")),
        ];
        let versions =
            versions.iter().map(|(folder, version)| (PathBuf::from(folder), version)).collect();
        let mut document: DocumentMut = manifest.parse().unwrap();
        update_manifest(&mut document, Path::new("/repo/apps/api"), &versions);
        let expected = manifest
            .replace("\"1.0.0\"", "\"1.0.1\"")
            .replace("\"^1.0\"", "\"^2.0.0\"")
            .replace("version = \"1.0\"\n", "version = \"3.0.0\"\n");
        assert_eq!(document.to_string(), expected);
    }
}
