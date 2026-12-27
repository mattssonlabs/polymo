//! Reads `polymo.toml`. This is the only place that knows which languages, registries and hosts
//! there are.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use polymo_cargo::Cargo;
use polymo_changesets::Changesets;
use polymo_git::Git;
use polymo_github::GitHub;
use polymo_go::Go;
use polymo_markdown::Markdown;
use polymo_node::Node;
use polymo_python::{Index, Python};
use polymo_release::{
    ByType, Config,
    interfaces::{ReleaseEcosystem, Rule, Target},
    rules::{ChangesHaveNotes, NotesListUsers, PublishedCodeIsInstalled},
    targets::{ForgeRelease, GitTag},
};
use polymo_run::{Runner, TaskSource};
use polymo_scripts::{CommandTarget, ScriptEcosystem, ScriptRule};
use polymo_shell::Shell;
use polymo_workspace::{DeclaredLinks, Ecosystem, LinkSource, Workspace};
use serde::Deserialize;

const FILE: &str = "polymo.toml";

/// Everything has a default, so a repo only needs this file to change something.
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", default, deny_unknown_fields)]
struct File {
    /// Built-in ones by name.
    ecosystems: Vec<BuiltInEcosystem>,
    /// Languages that Polymo doesn't know, by name.
    scripts: BTreeMap<String, Script>,
    /// Links between languages, which no manifest has.
    uses: BTreeMap<String, Vec<String>>,
    go: GoSettings,
    python: Index,
    release: ReleaseSettings,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum BuiltInEcosystem {
    Node,
    Cargo,
    Go,
    Python,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Script {
    command: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct GoSettings {
    published: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", default, deny_unknown_fields)]
struct ReleaseSettings {
    notes: String,
    rules: Vec<RuleSetting>,
    targets: Vec<TargetSetting>,
    /// Files that can never go live.
    ignore: Vec<String>,
    hold_back: Vec<String>,
    main_branch: String,
    release_branch: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RuleSetting {
    BuiltIn(BuiltInRule),
    Script(Script),
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum BuiltInRule {
    ChangesHaveNotes,
    NotesListUsers,
    PublishedCodeIsInstalled,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TargetSetting {
    BuiltIn(BuiltInTarget),
    Command { name: String, projects: Vec<String>, command: Vec<String> },
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum BuiltInTarget {
    GitTag,
    GithubRelease,
}

impl Default for File {
    fn default() -> Self {
        use BuiltInEcosystem::{Cargo, Go, Node, Python};
        Self {
            ecosystems: vec![Node, Cargo, Go, Python],
            scripts: BTreeMap::new(),
            uses: BTreeMap::new(),
            go: GoSettings::default(),
            python: Index::default(),
            release: ReleaseSettings::default(),
        }
    }
}

impl Default for ReleaseSettings {
    fn default() -> Self {
        Self {
            notes: Changesets::default().folder,
            rules: vec![
                RuleSetting::BuiltIn(BuiltInRule::ChangesHaveNotes),
                RuleSetting::BuiltIn(BuiltInRule::NotesListUsers),
            ],
            targets: vec![TargetSetting::BuiltIn(BuiltInTarget::GitTag)],
            ignore: vec!["**/*.test.*".into()],
            hold_back: vec![],
            main_branch: "main".into(),
            release_branch: "polymo/release".into(),
        }
    }
}

/// What a command needs to start.
pub struct Setup {
    pub root: PathBuf,
    links: Vec<Box<dyn LinkSource>>,
    pub release: Config,
    pub tasks: Box<dyn TaskSource>,
    pub runner: Box<dyn Runner>,
}

impl Setup {
    pub fn load_workspace(&self) -> Result<Workspace> {
        let ecosystems = self.release.ecosystems.iter();
        let ecosystems: Vec<_> =
            ecosystems.map(|ecosystem| ecosystem.as_ref() as &dyn Ecosystem).collect();
        Workspace::load(self.root.clone(), &ecosystems, &self.links)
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
    let File { ecosystems, scripts, uses, go, python, release } = file;
    let mut all: Vec<Box<dyn ReleaseEcosystem>> = vec![];
    for ecosystem in ecosystems {
        all.push(match ecosystem {
            BuiltInEcosystem::Node => Box::new(Node),
            BuiltInEcosystem::Cargo => Box::new(Cargo),
            BuiltInEcosystem::Go => Box::new(Go { published: go.published.clone() }),
            BuiltInEcosystem::Python => Box::new(Python { index: python.clone() }),
        });
    }
    for (id, Script { command }) in scripts {
        all.push(Box::new(ScriptEcosystem::new(id, command)));
    }
    let mut rules: Vec<Box<dyn Rule>> = vec![];
    for rule in release.rules {
        rules.push(match rule {
            RuleSetting::BuiltIn(BuiltInRule::ChangesHaveNotes) => {
                Box::new(ChangesHaveNotes::new(&release.ignore)?)
            }
            RuleSetting::BuiltIn(BuiltInRule::NotesListUsers) => Box::new(NotesListUsers),
            RuleSetting::BuiltIn(BuiltInRule::PublishedCodeIsInstalled) => {
                Box::new(PublishedCodeIsInstalled)
            }
            RuleSetting::Script(Script { command }) => Box::new(ScriptRule { command }),
        });
    }
    let targets = release.targets.into_iter().map(|target| -> Box<dyn Target> {
        match target {
            TargetSetting::BuiltIn(BuiltInTarget::GitTag) => Box::new(GitTag),
            TargetSetting::BuiltIn(BuiltInTarget::GithubRelease) => Box::new(ForgeRelease),
            TargetSetting::Command { name, projects, command } => {
                Box::new(CommandTarget { id: name, projects, command })
            }
        }
    });
    Ok(Setup {
        root: root.into(),
        tasks: Box::new(Markdown { files: vec!["README.md".into(), "CONTRIBUTING.md".into()] }),
        runner: Box::new(Shell),
        links: vec![Box::new(DeclaredLinks(uses))],
        release: Config {
            ecosystems: all,
            notes: Box::new(Changesets { folder: release.notes }),
            rules,
            targets: targets.collect(),
            repository: Box::new(Git { root: root.into(), remote: "origin".into() }),
            forge: Some(Box::new(GitHub::default())),
            format: Box::new(ByType),
            hold_back: release.hold_back,
            main_branch: release.main_branch,
            release_branch: release.release_branch,
        },
    })
}
