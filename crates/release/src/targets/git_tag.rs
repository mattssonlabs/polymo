use anyhow::Result;

use crate::{
    Release,
    interfaces::{Target, TargetContext},
};

/// Tags every version. This is also how Go modules are published.
pub struct GitTag;

impl Target for GitTag {
    fn id(&self) -> &'static str {
        "git tag"
    }

    fn has(&self, release: &Release, context: &TargetContext) -> Result<bool> {
        context.repository.has_ref(&format!("refs/tags/{}", release.tag))
    }

    fn publish(&self, release: &Release, context: &TargetContext) -> Result<()> {
        context.repository.push_ref(&format!("refs/tags/{}", release.tag), context.commit)
    }
}
