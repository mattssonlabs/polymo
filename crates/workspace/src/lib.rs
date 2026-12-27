//! What every part of Polymo builds on: the projects in a repo, and which ones use each other.

mod ecosystem;
mod links;
mod project;
mod workspace;

pub use ecosystem::Ecosystem;
pub use links::{DeclaredLinks, Link, LinkSource};
pub use project::{Project, ProjectName, Visibility};
pub use workspace::{Workspace, find_project};
