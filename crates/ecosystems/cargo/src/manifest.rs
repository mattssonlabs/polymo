use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use anyhow::Result;
use polymo_release::Release;
use polymo_support::{
    Run,
    manifest::{edit_toml, replace_text},
};
use polymo_workspace::Project;
use toml_edit::{DocumentMut, Item, TableLike};

use crate::metadata;

fn read_version(manifest: &Path) -> Result<Option<Item>> {
    let document: DocumentMut = fs::read_to_string(manifest)?.parse()?;
    Ok(document.get("package").and_then(|package| package.get("version")).cloned())
}

pub fn has_version(manifest: &Path) -> Result<bool> {
    Ok(read_version(manifest)?.is_some())
}

pub fn find_problem(root: &Path, project: &Project) -> Result<Option<String>> {
    let version = read_version(&project.folder(root).join("Cargo.toml"))?;
    let is_shared = version.is_some_and(|version| !version.is_str());
    Ok(is_shared.then(|| {
        format!(
            "{} shares its version with other crates. Give it its own `version` in {}/Cargo.toml.",
            project.name, project.path,
        )
    }))
}

pub fn write_versions(root: &Path, releases: &[&Release]) -> Result<()> {
    // Cargo answers with the actual folders, also when the root is a link
    let root = &root.canonicalize()?;
    let versions: BTreeMap<_, _> = releases
        .iter()
        .map(|release| (release.project.folder(root), release.version.as_str()))
        .collect();
    let packages = metadata::read(root)?;
    let mut folders: BTreeSet<_> = packages.iter().map(metadata::Package::folder).collect();
    folders.insert(root);
    for folder in folders {
        edit_toml(&folder.join("Cargo.toml"), |manifest| update(manifest, folder, &versions))?;
    }
    if !root.join("Cargo.lock").exists() {
        return Ok(());
    }
    // Only changes the crates in this repo. Doesn't need the internet if Cargo has seen the others.
    let update = || Run::new("cargo", root).args(["update", "--workspace"]);
    update().args(["--offline"]).output().or_else(|_| update().output())?;
    Ok(())
}

/// Changes a crate's own version, and the ones next to a `path` of another crate.
fn update(manifest: &mut DocumentMut, folder: &Path, versions: &BTreeMap<PathBuf, &str>) {
    if let Some(version) = versions.get(folder) {
        let package = manifest.get_mut("package");
        replace_text(package.and_then(|package| package.get_mut("version")), version);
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
    versions: &BTreeMap<PathBuf, &str>,
) {
    for field in ["dependencies", "dev-dependencies", "build-dependencies"] {
        let dependencies = table.get_mut(field).and_then(Item::as_table_like_mut);
        for (_, dependency) in dependencies.into_iter().flat_map(TableLike::iter_mut) {
            let Some(dependency) = dependency.as_table_like_mut() else { continue };
            let path = dependency.get("path").and_then(Item::as_str);
            let used = path.and_then(|path| versions.get(&normalize(&folder.join(path))));
            let old = dependency.get("version").and_then(Item::as_str);
            if let (Some(version), Some(old)) = (used, old) {
                let operator =
                    &old[..old.len() - old.trim_start_matches(['=', '^', '~', ' ']).len()];
                let new = format!("{operator}{version}");
                replace_text(dependency.get_mut("version"), &new);
            }
        }
    }
}

/// Removes `..`, like `apps/api/../../packages/prices`.
fn normalize(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for part in path {
        if part == ".." {
            result.pop();
        } else if part != "." {
            result.push(part);
        }
    }
    result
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
        let versions = BTreeMap::from([
            (PathBuf::from("/repo/apps/api"), "1.0.1"),
            (PathBuf::from("/repo/packages/prices"), "2.0.0"),
            (PathBuf::from("/repo/packages/dates"), "3.0.0"),
            (PathBuf::from("/repo/packages/itoa"), "4.0.0"),
        ]);
        let mut document: DocumentMut = manifest.parse().unwrap();
        update(&mut document, Path::new("/repo/apps/api"), &versions);
        let expected = manifest
            .replace("\"1.0.0\"", "\"1.0.1\"")
            .replace("\"^1.0\"", "\"^2.0.0\"")
            .replace("version = \"1.0\"\n", "version = \"3.0.0\"\n");
        assert_eq!(document.to_string(), expected);
    }
}
