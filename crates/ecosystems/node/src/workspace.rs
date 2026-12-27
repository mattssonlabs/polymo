use std::{collections::BTreeMap, fs, path::Path};

use anyhow::{Context, Result, bail};
use globset::{GlobBuilder, GlobSet};
use ignore::WalkBuilder;
use polymo_workspace::{Project, ProjectId, find_path};
use relative_path::{RelativePath, RelativePathBuf};
use serde::Deserialize;

use crate::{ID, manifest::Manifest};

#[derive(Default, Deserialize)]
#[serde(default)]
struct PnpmWorkspace {
    packages: Vec<String>,
}

/// Reads every package.json in the pnpm workspace, by its folder.
pub fn find_manifests(root: &Path) -> Result<BTreeMap<RelativePathBuf, Manifest>> {
    if !root.join("package.json").exists() {
        return Ok(BTreeMap::new());
    }
    for lockfile in ["package-lock.json", "yarn.lock", "bun.lock"] {
        if root.join(lockfile).exists() {
            bail!("Found {lockfile}, but only pnpm is supported for now.");
        }
    }
    let settings = root.join("pnpm-workspace.yaml");
    let PnpmWorkspace { packages } = if settings.exists() {
        serde_saphyr::from_str(&fs::read_to_string(settings)?)
            .context("Can't read pnpm-workspace.yaml")?
    } else {
        PnpmWorkspace::default()
    };
    let (excluded, included): (Vec<_>, Vec<_>) =
        packages.iter().partition(|pattern| pattern.starts_with('!'));
    let included = to_glob_set(included.iter().map(|pattern| pattern.as_str()))?;
    let excluded = to_glob_set(excluded.iter().map(|pattern| &pattern[1..]))?;

    let mut manifests = BTreeMap::from([(".".into(), Manifest::read(root)?)]);
    if packages.is_empty() {
        return Ok(manifests);
    }
    let files =
        WalkBuilder::new(root).filter_entry(|entry| entry.file_name() != "node_modules").build();
    for file in files {
        let file = file?;
        if file.file_name() != "package.json" {
            continue;
        }
        let folder = file.path().parent().expect("a file should be in a folder");
        let path = find_path(root, folder)?;
        if included.is_match(path.as_str()) && !excluded.is_match(path.as_str()) {
            manifests.insert(path, Manifest::read(folder)?);
        }
    }
    Ok(manifests)
}

fn to_glob_set<'a>(patterns: impl Iterator<Item = &'a str>) -> Result<GlobSet> {
    let mut set = GlobSet::builder();
    for pattern in patterns {
        let pattern = pattern.trim_start_matches("./").trim_end_matches('/');
        set.add(GlobBuilder::new(pattern).literal_separator(true).build()?);
    }
    Ok(set.build()?)
}

pub fn find_projects(root: &Path) -> Result<Vec<Project>> {
    let manifests = find_manifests(root)?;
    let find_id = |path: &RelativePath, name: &str, range: &str| -> Option<ProjectId> {
        if let Some(range) = range.strip_prefix("workspace:") {
            // `workspace:other@*` installs `other` under another name
            let alias = range.rfind('@').filter(|index| *index > 0);
            let name = alias.map_or(name, |index| &range[..index]);
            return Some(ProjectId::new(ID.clone(), name.into()));
        }
        let target = range.strip_prefix("link:").or_else(|| range.strip_prefix("file:"))?;
        let name = manifests.get(&join(path, target))?.name.clone()?;
        Some(ProjectId::new(ID.clone(), name))
    };
    let projects = manifests.iter().filter_map(|(path, manifest)| {
        let dependencies = manifest.dependencies();
        Some(Project {
            path: path.clone(),
            ecosystem: ID.clone(),
            name: manifest.name.clone()?,
            version: manifest.version.clone().map(Into::into),
            visibility: manifest.visibility(),
            dependencies: dependencies
                .filter_map(|(_, name, range)| find_id(path, name, range))
                .collect(),
        })
    });
    Ok(projects.collect())
}

/// Follows a path like `../ui` from a folder.
fn join(from: &RelativePath, path: &str) -> RelativePathBuf {
    let path = from.join_normalized(path);
    if path.as_str().is_empty() { ".".into() } else { path }
}
