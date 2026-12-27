//! What every part of Polymo builds on: the projects in a repo, and how they depend on each other.

mod dependency_source;
mod ecosystem;
mod project;
mod workspace;

pub use dependency_source::{DeclaredDependencies, DependencySource};
pub use ecosystem::{Ecosystem, EcosystemId};
pub use project::{Project, ProjectId, Version, Visibility};
pub use workspace::{Workspace, find_project};
