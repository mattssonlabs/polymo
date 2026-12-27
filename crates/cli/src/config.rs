//! Reads `polymo.toml`. This is the only place that knows which languages there are.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use polymo_cargo::Cargo;
use polymo_changesets::Changesets;
use polymo_release::{ByType, Config, interfaces::ReleaseEcosystem};
use polymo_workspace::{Ecosystem, Workspace};
use serde::Deserialize;

const FILE: &str = "polymo.toml";

/// Everything has a default, so a repo only needs this file to change something.
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", default, deny_unknown_fields)]
struct File {
    /// Built-in ones by name.
    ecosystems: Vec<BuiltInEcosystem>,
    release: ReleaseSettings,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum BuiltInEcosystem {
    Cargo,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", default, deny_unknown_fields)]
struct ReleaseSettings {
    notes: String,
    hold_back: Vec<String>,
}

impl Default for File {
    fn default() -> Self {
        use BuiltInEcosystem::Cargo;
        Self { ecosystems: vec![Cargo], release: ReleaseSettings::default() }
    }
}

impl Default for ReleaseSettings {
    fn default() -> Self {
        Self { notes: Changesets::default().folder, hold_back: vec![] }
    }
}

/// What a command needs to start.
pub struct Setup {
    pub root: PathBuf,
    pub release: Config,
}

impl Setup {
    pub fn load_workspace(&self) -> Result<Workspace> {
        let ecosystems = self.release.ecosystems.iter();
        let ecosystems: Vec<_> =
            ecosystems.map(|ecosystem| ecosystem.as_ref() as &dyn Ecosystem).collect();
        Workspace::load(self.root.clone(), &ecosystems, &[])
    }
}

/// Finds the repo that a folder is in, and what's in its config.
pub fn load(folder: &Path) -> Result<Setup> {
    let is_root = |folder: &&Path| folder.join(FILE).exists() || folder.join(".git").exists();
    let Some(root) = folder.ancestors().find(is_root) else {
        bail!("There's no {FILE} or Git repository here.");
    };
    let file = root.join(FILE);
    let file = if file.exists() {
        toml::from_str(&fs::read_to_string(file)?).with_context(|| format!("Can't read {FILE}"))?
    } else {
        File::default()
    };
    let File { ecosystems, release } = file;
    let mut all: Vec<Box<dyn ReleaseEcosystem>> = vec![];
    for ecosystem in ecosystems {
        all.push(match ecosystem {
            BuiltInEcosystem::Cargo => Box::new(Cargo),
        });
    }
    Ok(Setup {
        root: root.into(),
        release: Config {
            ecosystems: all,
            notes: Box::new(Changesets { folder: release.notes }),
            format: Box::new(ByType),
            hold_back: release.hold_back,
        },
    })
}
