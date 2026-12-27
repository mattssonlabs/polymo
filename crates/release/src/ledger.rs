use std::{collections::BTreeMap, fs, path::Path};

use anyhow::{Context, Result};
use polymo_workspace::Version;
use serde::{Deserialize, Serialize};

use crate::{Bump, Release, ReleaseNote};

/// The last release of every project. It's committed, so it shows what a release was meant to
/// include, no matter how much of it was published.
const LEDGER_FILE: &str = ".polymo/releases.json";

/// By the text of the `ProjectId`.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Ledger(BTreeMap<String, Entry>);

#[derive(Debug, Serialize, Deserialize)]
struct Entry {
    version: Version,
    tag: String,
    bump: Bump,
    notes: Vec<ReleaseNote>,
}

impl Ledger {
    pub fn load(root: &Path) -> Result<Self> {
        let file = root.join(LEDGER_FILE);
        if !file.exists() {
            return Ok(Self::default());
        }
        let content = fs::read_to_string(file)?;
        serde_json::from_str(&content).with_context(|| format!("Can't read {LEDGER_FILE}"))
    }

    pub fn save(&self, root: &Path) -> Result<()> {
        let file = root.join(LEDGER_FILE);
        fs::create_dir_all(file.parent().expect("the ledger should be in a folder"))?;
        Ok(fs::write(file, serde_json::to_string_pretty(self)? + "\n")?)
    }

    pub fn add(&mut self, release: &Release) {
        let Release { project, bump, version, tag, notes } = release.clone();
        self.0.insert(project.id().to_string(), Entry { version, tag, bump, notes });
    }
}
