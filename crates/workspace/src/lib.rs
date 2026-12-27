//! The projects in a repo, and how they depend on each other.

mod ecosystem;
mod project;
mod workspace;

pub use ecosystem::{Ecosystem, EcosystemId};
pub use project::{Project, ProjectId, Version, Visibility};
pub use workspace::{Workspace, find_project};
