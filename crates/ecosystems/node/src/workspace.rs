use std::{collections::BTreeMap, fs, path::Path};

use anyhow::{Context, Result, bail};
use globset::{GlobBuilder, GlobSet};
use ignore::WalkBuilder;
use polymo_workspace::Project;
use serde::Deserialize;

use crate::manifest::Manifest;

#[derive(Default, Deserialize)]
#[serde(default)]
struct PnpmWorkspace {
    packages: Vec<String>,
}

/// Reads every package.json in the pnpm workspace, by its folder.
pub fn find_manifests(root: &Path) -> Result<BTreeMap<String, Manifest>> {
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

    let mut manifests = BTreeMap::from([(".".to_string(), Manifest::read(root)?)]);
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
        let folder = file.path().parent().expect("a file is in a folder");
        let path = to_text(folder.strip_prefix(root)?);
        if included.is_match(&path) && !excluded.is_match(&path) {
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

fn to_text(path: &Path) -> String {
    let parts: Vec<_> = path.iter().map(|part| part.to_string_lossy()).collect();
    parts.join("/")
}

pub fn find_projects(root: &Path) -> Result<Vec<Project>> {
    let manifests = find_manifests(root)?;
    let find_used = |path: &str, name: &str, range: &str| -> Option<String> {
        if let Some(range) = range.strip_prefix("workspace:") {
            // `workspace:other@*` installs `other` under another name
            let alias = range.rfind('@').filter(|index| *index > 0);
            return Some(alias.map_or(name, |index| &range[..index]).into());
        }
        let target = range.strip_prefix("link:").or_else(|| range.strip_prefix("file:"))?;
        manifests.get(&join(path, target))?.name.clone()
    };
    let projects = manifests.iter().filter_map(|(path, manifest)| {
        let dependencies = manifest.dependencies();
        Some(Project {
            path: path.clone(),
            ecosystem: String::new(),
            name: manifest.name.clone()?,
            version: manifest.version.clone(),
            published: manifest.published(),
            uses: dependencies
                .filter_map(|(_, name, range)| find_used(path, name, range))
                .collect(),
        })
    });
    Ok(projects.collect())
}

/// Follows a relative path from a folder, both relative to the root.
pub fn join(from: &str, path: &str) -> String {
    let mut parts: Vec<_> = from.split('/').filter(|part| *part != ".").collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => drop(parts.pop()),
            part => parts.push(part),
        }
    }
    if parts.is_empty() { ".".into() } else { parts.join("/") }
}
