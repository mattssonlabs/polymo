use std::{collections::BTreeMap, fs, path::Path};

use anyhow::{Context, Result};
use jsonc_parser::{
    ParseOptions,
    cst::{CstInputValue, CstRootNode},
};
use polymo_release::Release;
use polymo_support::Run;
use polymo_workspace::Visibility;
use serde::Deserialize;

use crate::workspace::find_manifests;

type Dependencies = BTreeMap<String, String>;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Manifest {
    pub name: Option<String>,
    pub version: Option<String>,
    pub private: Option<bool>,
    pub publish_config: Option<PublishConfig>,
    pub dependencies: Dependencies,
    pub dev_dependencies: Dependencies,
    pub optional_dependencies: Dependencies,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct PublishConfig {
    pub registry: Option<String>,
}

impl Manifest {
    pub fn read(folder: &Path) -> Result<Self> {
        let file = folder.join("package.json");
        let read = || Ok::<_, anyhow::Error>(serde_json::from_str(&fs::read_to_string(&file)?)?);
        read().with_context(|| format!("Can't read {}", file.display()))
    }

    /// npm publishes a project that doesn't say anything. One with `publishConfig` is meant for it.
    pub fn visibility(&self) -> Option<Visibility> {
        match (self.private, &self.publish_config) {
            (Some(true), _) => Some(Visibility::Private),
            (Some(false), _) | (None, Some(_)) => Some(Visibility::Public),
            (None, None) => None,
        }
    }

    /// Everything that can end up in the project, by the name of the field. Bundlers also include
    /// `devDependencies`.
    pub fn dependencies(&self) -> impl Iterator<Item = (&'static str, &String, &String)> {
        [
            ("dependencies", &self.dependencies),
            ("devDependencies", &self.dev_dependencies),
            ("optionalDependencies", &self.optional_dependencies),
        ]
        .into_iter()
        .flat_map(|(field, list)| list.iter().map(move |(name, range)| (field, name, range)))
    }
}

pub fn write_versions(root: &Path, releases: &[&Release]) -> Result<()> {
    let versions: BTreeMap<_, _> = releases
        .iter()
        .map(|release| (release.project.name.as_str(), release.version.as_str()))
        .collect();
    let mut has_new_ranges = false;
    for (path, manifest) in find_manifests(root)? {
        let version = manifest.name.as_deref().and_then(|name| versions.get(name));
        let mut edits: Vec<_> =
            version.map(|version| (vec!["version"], (*version).to_string())).into_iter().collect();
        for (field, name, range) in manifest.dependencies() {
            let version = versions.get(name.as_str());
            if let Some(range) = version.and_then(|version| update_range(range, version)) {
                edits.push((vec![field, name], range));
                has_new_ranges = true;
            }
        }
        if edits.is_empty() {
            continue;
        }
        let file = path.to_path(root).join("package.json");
        fs::write(&file, edit(&fs::read_to_string(&file)?, &edits)?)?;
    }
    // The lockfile has the ranges, but not the versions of projects in the repo
    if has_new_ranges {
        Run::new("pnpm", root).args(["install", "--lockfile-only"]).output()?;
    }
    Ok(())
}

/// `workspace:*` and `workspace:^` fit any version, but `workspace:^1.0.0` doesn't.
fn update_range(range: &str, version: &str) -> Option<String> {
    let range = range.strip_prefix("workspace:")?;
    let old = range.trim_start_matches(['^', '~']);
    let operator = &range[..range.len() - old.len()];
    old.starts_with(|first: char| first.is_ascii_digit())
        .then(|| format!("workspace:{operator}{version}"))
}

/// Changes texts in a JSON file, and keeps everything around them.
fn edit(content: &str, edits: &[(Vec<&str>, String)]) -> Result<String> {
    let root = CstRootNode::parse(content, &ParseOptions::default())?;
    for (path, value) in edits {
        let mut property = None;
        let mut object = root.object_value();
        for name in path {
            property = object.and_then(|object| object.get(name));
            object = property.as_ref().and_then(jsonc_parser::cst::CstObjectProp::object_value);
        }
        if let Some(property) = property {
            property.set_value(CstInputValue::String(value.clone()));
        }
    }
    Ok(root.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_formatting() {
        let before = "{ \"name\": \"web\",\n\t\"version\": \"1.0.0\", \"dependencies\": { \"ui\": \"workspace:^1.0.0\" } }\n";
        let edits = [
            (vec!["version"], "2.0.0".into()),
            (vec!["dependencies", "ui"], "workspace:^2.0.0".into()),
        ];
        let after = before.replace("1.0.0", "2.0.0");
        assert_eq!(edit(before, &edits).unwrap(), after);
    }

    #[test]
    fn only_updates_ranges_with_a_version() {
        assert_eq!(update_range("workspace:^1.0.0", "2.0.0").unwrap(), "workspace:^2.0.0");
        assert_eq!(update_range("workspace:1.0.0", "2.0.0").unwrap(), "workspace:2.0.0");
        for range in ["workspace:*", "workspace:^", "^1.0.0"] {
            assert_eq!(update_range(range, "2.0.0"), None);
        }
    }
}
