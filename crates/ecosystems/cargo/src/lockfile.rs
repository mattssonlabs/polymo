use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use polymo_release::interfaces::Lockfile;
use polymo_support::lock_graph::{LockedPackage, find_external};
use serde::Deserialize;

pub struct CargoLock;

#[derive(Deserialize)]
struct Content {
    #[serde(default)]
    package: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    version: String,
    /// Left out for crates in this repo.
    source: Option<String>,
    #[serde(default)]
    dependencies: Vec<String>,
}

impl Lockfile for CargoLock {
    fn path(&self) -> &'static str {
        "Cargo.lock"
    }

    fn read(&self, content: &str) -> Result<BTreeMap<String, BTreeSet<String>>> {
        let Content { package: entries } = toml::from_str(content)?;
        // `name`, or `name version` when there are several
        let find = |reference: &String| {
            let mut parts = reference.split(' ');
            let (name, version) = (parts.next(), parts.next());
            entries.iter().position(|entry| {
                Some(entry.name.as_str()) == name
                    && version.is_none_or(|version| entry.version == version)
            })
        };
        let packages: Vec<_> = entries
            .iter()
            .map(|entry| LockedPackage {
                id: format!("{} {}", entry.name, entry.version),
                is_local: entry.source.is_none(),
                uses: entry.dependencies.iter().filter_map(find).collect(),
            })
            .collect();
        let local = entries.iter().enumerate().filter(|(_, entry)| entry.source.is_none());
        Ok(local
            .map(|(index, entry)| (entry.name.clone(), find_external(&packages, index)))
            .collect())
    }
}
