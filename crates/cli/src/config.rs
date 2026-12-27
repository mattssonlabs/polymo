use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use polymo_cargo::{Cargo, CargoReleaser};
use polymo_changesets::Changesets;
use polymo_git::Git;
use polymo_github::GitHub;
use polymo_go::{Go, GoReleaser};
use polymo_node::{Node, NodeReleaser};
use polymo_python::{Index, Python, PythonReleaser};
use polymo_release::{
    ByType, Config,
    interfaces::{Releaser, Rule, Target},
    rules::{ChangesHaveNotes, NotesListDependents, PublishedCodeIsInstalled},
    targets::{ForgeRelease, GitTag},
};
use polymo_scripts::CommandTarget;
use polymo_workspace::{Ecosystem, Workspace};
use relative_path::RelativePathBuf;
use serde::Deserialize;

const FILE: &str = "polymo.toml";

/// Everything has a default, so a repo only needs this file to change something.
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", default, deny_unknown_fields)]
struct File {
    /// Built-in ones by name.
    ecosystems: Vec<BuiltInEcosystem>,
    /// The ones that no manifest can list, like a website that depends on a Rust package.
    dependencies: BTreeMap<String, Vec<String>>,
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

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct GoSettings {
    public: Vec<RelativePathBuf>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", default, deny_unknown_fields)]
struct ReleaseSettings {
    notes: RelativePathBuf,
    rules: Vec<BuiltInRule>,
    targets: Vec<TargetSetting>,
    /// Files that can never go live.
    ignore: Vec<String>,
    hold_back: Vec<String>,
    main_branch: String,
    release_branch: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum BuiltInRule {
    ChangesHaveNotes,
    NotesListDependents,
    PublishedCodeIsInstalled,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TargetSetting {
    BuiltIn(BuiltInTarget),
    Command { name: String, projects: Vec<RelativePathBuf>, command: Vec<String> },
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
            dependencies: BTreeMap::new(),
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
            rules: vec![BuiltInRule::ChangesHaveNotes, BuiltInRule::NotesListDependents],
            targets: vec![TargetSetting::BuiltIn(BuiltInTarget::GitTag)],
            ignore: vec!["**/*.test.*".into()],
            hold_back: vec![],
            main_branch: "main".into(),
            release_branch: "polymo/release".into(),
        }
    }
}

pub struct Setup {
    root: PathBuf,
    ecosystems: Vec<Box<dyn Ecosystem>>,
    dependencies: BTreeMap<String, Vec<String>>,
    pub release: Config,
}

impl Setup {
    pub fn load_workspace(&self) -> Result<Workspace> {
        let ecosystems: Vec<_> = self.ecosystems.iter().map(AsRef::as_ref).collect();
        Workspace::load(self.root.clone(), &ecosystems, &self.dependencies)
    }
}

/// What a language can do, for each part of Polymo.
struct Language {
    ecosystem: Box<dyn Ecosystem>,
    releaser: Box<dyn Releaser>,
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
    let File { ecosystems, dependencies, go, python, release } = file;
    let languages = ecosystems.into_iter().map(|ecosystem| match ecosystem {
        BuiltInEcosystem::Node => {
            Language { ecosystem: Box::new(Node), releaser: Box::new(NodeReleaser) }
        }
        BuiltInEcosystem::Cargo => {
            Language { ecosystem: Box::new(Cargo), releaser: Box::new(CargoReleaser) }
        }
        BuiltInEcosystem::Go => Language {
            ecosystem: Box::new(Go { public: go.public.clone() }),
            releaser: Box::new(GoReleaser),
        },
        BuiltInEcosystem::Python => Language {
            ecosystem: Box::new(Python),
            releaser: Box::new(PythonReleaser { index: python.clone() }),
        },
    });
    let (mut ecosystems, mut releasers) = (vec![], BTreeMap::new());
    for Language { ecosystem, releaser } in languages {
        releasers.insert(ecosystem.id().clone(), releaser);
        ecosystems.push(ecosystem);
    }
    let mut rules: Vec<Box<dyn Rule>> = vec![];
    for rule in release.rules {
        rules.push(match rule {
            BuiltInRule::ChangesHaveNotes => Box::new(ChangesHaveNotes::new(&release.ignore)?),
            BuiltInRule::NotesListDependents => Box::new(NotesListDependents),
            BuiltInRule::PublishedCodeIsInstalled => Box::new(PublishedCodeIsInstalled),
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
        ecosystems,
        dependencies,
        release: Config {
            releasers,
            notes: Box::new(Changesets { folder: release.notes }),
            rules,
            targets: targets.collect(),
            repository: Box::new(Git { root: root.into(), remote: "origin".into() }),
            forge: Some(Box::new(GitHub)),
            format: Box::new(ByType),
            hold_back: release.hold_back,
            main_branch: release.main_branch,
            release_branch: release.release_branch,
        },
    })
}
