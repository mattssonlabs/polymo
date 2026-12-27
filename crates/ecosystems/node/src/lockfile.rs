use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use polymo_release::interfaces::Lockfile;
use polymo_support::lock_graph::{LockedPackage, find_external};
use serde::Deserialize;

use crate::workspace::join;

pub struct PnpmLock;

#[derive(Default, Deserialize)]
#[serde(default)]
struct Content {
    importers: BTreeMap<String, Importer>,
    snapshots: BTreeMap<String, Snapshot>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Importer {
    dependencies: BTreeMap<String, Resolved>,
    dev_dependencies: BTreeMap<String, Resolved>,
    optional_dependencies: BTreeMap<String, Resolved>,
}

#[derive(Deserialize)]
struct Resolved {
    version: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Snapshot {
    dependencies: BTreeMap<String, String>,
    optional_dependencies: BTreeMap<String, String>,
}

impl Lockfile for PnpmLock {
    fn path(&self) -> &'static str {
        "pnpm-lock.yaml"
    }

    fn read(&self, content: &str) -> Result<BTreeMap<String, BTreeSet<String>>> {
        // pnpm can put its own version in a document before the actual lockfile
        let content = content.rsplit("\n---\n").next().unwrap_or(content);
        let Content { importers, snapshots } =
            serde_saphyr::from_str_with_options(content, serde_saphyr::options! { budget: None })?;

        let folders: BTreeMap<_, _> = importers.keys().zip(0..).collect();
        let ids: BTreeMap<_, _> = snapshots.keys().zip(importers.len()..).collect();
        let find = |from: &str, name: &str, version: &str| match version.strip_prefix("link:") {
            Some(path) => folders.get(&join(from, path)).copied(),
            // An alias has the actual name in its version
            None => ids
                .get(&format!("{name}@{version}"))
                .or_else(|| ids.get(&version.to_string()))
                .copied(),
        };
        let local = importers.iter().map(|(path, importer)| {
            let Importer { dependencies, dev_dependencies, optional_dependencies } = importer;
            let all = dependencies.iter().chain(dev_dependencies).chain(optional_dependencies);
            LockedPackage {
                id: path.clone(),
                is_local: true,
                uses: all.filter_map(|(name, to)| find(path, name, &to.version)).collect(),
            }
        });
        let external = snapshots.iter().map(|(id, snapshot)| {
            let all = snapshot.dependencies.iter().chain(&snapshot.optional_dependencies);
            LockedPackage {
                id: id.clone(),
                is_local: false,
                uses: all.filter_map(|(name, version)| find(".", name, version)).collect(),
            }
        });
        let packages: Vec<_> = local.chain(external).collect();
        Ok(folders
            .iter()
            .map(|(path, index)| ((*path).clone(), find_external(&packages, *index)))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_dependencies_through_other_projects() {
        let content = "---
lockfileVersion: '9.0'
importers:
  .:
    packageManagerDependencies:
      pnpm:
        specifier: 12.30.1
        version: 12.30.1
---
importers:
  .: {}
  apps/web:
    dependencies:
      '@workspace/ui':
        specifier: workspace:*
        version: link:../../packages/ui
  packages/ui:
    dependencies:
      debug:
        specifier: ^4.0.0
        version: 4.4.0
snapshots:
  debug@4.4.0:
    dependencies:
      ms: 2.1.3
  ms@2.1.3: {}
";
        let lock = PnpmLock.read(content).unwrap();
        let expected = BTreeSet::from(["debug@4.4.0".into(), "ms@2.1.3".into()]);
        assert_eq!(lock["apps/web"], expected);
        assert!(lock["."].is_empty());
    }
}
