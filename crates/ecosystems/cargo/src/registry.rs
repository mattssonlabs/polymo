use std::path::Path;

use anyhow::Result;
use polymo_release::{
    Release,
    interfaces::{Target, TargetContext},
};
use polymo_support::{CommandError, Run};
use polymo_workspace::{Project, Visibility};

use crate::metadata;

/// crates.io, or the first registry under `publish` in a crate's Cargo.toml.
pub struct CratesIo;

fn get_registry(root: &Path, name: &str) -> Result<String> {
    let packages = metadata::read(root)?;
    let own = packages.into_iter().find(|package| package.name == name);
    let registry = own.and_then(|package| package.publish?.into_iter().next());
    Ok(registry.unwrap_or_else(|| "crates-io".into()))
}

impl Target for CratesIo {
    fn id(&self) -> &'static str {
        "crates.io"
    }

    fn accepts(&self, project: &Project) -> bool {
        project.visibility == Some(Visibility::Public)
    }

    fn has(&self, release: &Release, context: &TargetContext) -> Result<bool> {
        let name = &release.project.name;
        let registry = get_registry(context.root, name)?;
        // With a registry, Cargo doesn't answer with the crate in this repo
        let version = format!("{name}@{}", release.version);
        let args = ["info", &version, "--registry", &registry];
        match Run::new("cargo", context.root).args(args).output() {
            Ok(_) => Ok(true),
            Err(error) => match error.downcast_ref::<CommandError>() {
                Some(failed) if failed.output.contains("error: could not find `") => Ok(false),
                _ => Err(error),
            },
        }
    }

    fn publish(&self, release: &Release, context: &TargetContext) -> Result<()> {
        let name = &release.project.name;
        let registry = get_registry(context.root, name)?;
        let args = ["publish", "--package", name, "--registry", &registry];
        Run::new("cargo", context.root).args(args).output()?;
        Ok(())
    }
}
