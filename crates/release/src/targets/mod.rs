//! Targets that only need the interfaces. Registries are part of their ecosystem.

mod forge_release;
mod git_tag;

pub use forge_release::ForgeRelease;
pub use git_tag::GitTag;
