use std::{collections::BTreeMap, fs, path::Path};

use anyhow::{Context, Result};
use polymo_workspace::Workspace;
use serde::{Deserialize, Serialize};

use crate::{Bump, Release, Text};

/// The last release of every project. It's committed, so it shows what a release was meant to
/// include, no matter how much of it was published. It also holds the version of projects whose
/// language has no place for one, like Go.
pub const LEDGER_FILE: &str = ".polymo/releases.json";

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Ledger(BTreeMap<String, Entry>);

#[derive(Debug, Serialize, Deserialize)]
struct Entry {
    version: String,
    tag: String,
    bump: Bump,
    texts: Vec<Text>,
}

impl Ledger {
    /// Reads it from the content of its file, if there is one.
    pub fn parse(content: Option<&str>) -> Result<Self> {
        content.map_or_else(
            || Ok(Self::default()),
            |content| {
                serde_json::from_str(content).with_context(|| format!("Can't read {LEDGER_FILE}"))
            },
        )
    }

    pub fn load(root: &Path) -> Result<Self> {
        let file = root.join(LEDGER_FILE);
        let content = file.exists().then(|| fs::read_to_string(&file)).transpose()?;
        Self::parse(content.as_deref())
    }

    pub fn save(&self, root: &Path) -> Result<()> {
        let file = root.join(LEDGER_FILE);
        fs::create_dir_all(file.parent().expect("the ledger is in a folder"))?;
        Ok(fs::write(file, serde_json::to_string_pretty(self)? + "\n")?)
    }

    pub fn add(&mut self, release: &Release) {
        let Release { project, bump, version, tag, texts } = release.clone();
        self.0.insert(project.key(), Entry { version, tag, bump, texts });
    }

    pub fn version_of(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(|entry| entry.version.as_str())
    }

    /// Every release, in the order they have to be published. Leaves out projects that no longer
    /// exist.
    pub fn releases<'a>(&self, workspace: &'a Workspace) -> Vec<Release<'a>> {
        let projects = workspace.sorted_by_use().into_iter();
        projects
            .filter_map(|project| {
                let Entry { version, tag, bump, texts } = self.0.get(&project.key())?;
                Some(Release {
                    project,
                    bump: *bump,
                    version: version.clone(),
                    tag: tag.clone(),
                    texts: texts.clone(),
                })
            })
            .collect()
    }
}
