use anyhow::Result;
use polymo_release::{
    Release,
    interfaces::{Target, TargetContext},
};
use polymo_support::{CommandError, Run};
use polymo_workspace::{Project, Visibility};

use crate::manifest::Manifest;

/// npm, or the registry under `publishConfig` in a project's package.json.
pub struct Npm;

impl Target for Npm {
    fn id(&self) -> &'static str {
        "npm"
    }

    fn accepts(&self, project: &Project) -> bool {
        project.visibility == Some(Visibility::Public)
    }

    fn has(&self, release: &Release, context: &TargetContext) -> Result<bool> {
        let folder = release.project.path.to_logical_path(context.root);
        let version = format!("{}@{}", release.project.name, release.version);
        let registry = Manifest::read(&folder)?.publish_config.and_then(|config| config.registry);
        let registry = registry.map(|url| format!("--registry={url}"));
        // Uses npm's own settings, for example to sign in to a private registry
        let view = Run::new("npm", &folder).args(["view", &version, "version", "--json"]);
        match view.args(registry).output() {
            Ok(_) => Ok(true),
            Err(error) => match error.downcast_ref::<CommandError>() {
                Some(failed) if failed.output.contains(r#""code": "E404""#) => Ok(false),
                _ => Err(error),
            },
        }
    }

    fn publish(&self, release: &Release, context: &TargetContext) -> Result<()> {
        // Unlike npm, pnpm replaces `workspace:` ranges. It only publishes from certain branches by
        // default, but a release can be on any commit.
        let folder = release.project.path.to_logical_path(context.root);
        Run::new("pnpm", &folder).args(["publish", "--no-git-checks"]).output()?;
        Ok(())
    }
}
