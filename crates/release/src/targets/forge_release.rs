use anyhow::{Context, Result};

use crate::{
    Release,
    interfaces::{Forge, Target, TargetContext},
};

/// Creates a release page on the website that hosts the repo. Goes after [`super::GitTag`].
pub struct ForgeRelease;

fn forge<'a>(context: &TargetContext<'a>) -> Result<&'a dyn Forge> {
    context.forge.context("The config has no forge, like GitHub.")
}

impl Target for ForgeRelease {
    fn id(&self) -> &'static str {
        "release page"
    }

    fn has(&self, release: &Release, context: &TargetContext) -> Result<bool> {
        forge(context)?.has_release(&release.tag)
    }

    fn publish(&self, release: &Release, context: &TargetContext) -> Result<()> {
        forge(context)?.create_release(&release.tag, &context.format.format(release))
    }
}
