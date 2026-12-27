use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use polymo_release::interfaces::Lockfile;
use polymo_support::lock_graph::{LockedPackage, find_external};
use serde::Deserialize;

pub struct UvLock;

#[derive(Deserialize)]
struct Content {
    #[serde(default)]
    package: Vec<Package>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Package {
    name: String,
    version: Option<String>,
    source: BTreeMap<String, toml::Value>,
    #[serde(default)]
    dependencies: Vec<Reference>,
    #[serde(default)]
    optional_dependencies: BTreeMap<String, Vec<Reference>>,
}

#[derive(Deserialize)]
struct Reference {
    name: String,
    /// Only there when the lockfile has several versions, for example for different systems.
    version: Option<String>,
}

impl Package {
    fn is_local(&self) -> bool {
        ["editable", "virtual", "directory"].iter().any(|kind| self.source.contains_key(*kind))
    }
}

impl Lockfile for UvLock {
    fn path(&self) -> &'static str {
        "uv.lock"
    }

    fn read(&self, content: &str) -> Result<BTreeMap<String, BTreeSet<String>>> {
        let Content { package: entries } = toml::from_str(content)?;
        let find = |reference: &Reference| -> Vec<usize> {
            let is_match = |entry: &Package| {
                entry.name == reference.name
                    && (reference.version.is_none() || entry.version == reference.version)
            };
            (0..entries.len()).filter(|index| is_match(&entries[*index])).collect()
        };
        let packages: Vec<_> = entries
            .iter()
            .map(|entry| {
                let optional = entry.optional_dependencies.values().flatten();
                LockedPackage {
                    id: format!("{} {}", entry.name, entry.version.as_deref().unwrap_or_default()),
                    is_local: entry.is_local(),
                    uses: entry.dependencies.iter().chain(optional).flat_map(find).collect(),
                }
            })
            .collect();
        let local = entries.iter().enumerate().filter(|(_, entry)| entry.is_local());
        Ok(local
            .map(|(index, entry)| (entry.name.clone(), find_external(&packages, index)))
            .collect())
    }
}
