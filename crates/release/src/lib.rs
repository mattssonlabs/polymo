//! Polymo Release. Turns notes about changes into new versions, changelogs and published packages.
//!
//! Everything that depends on a language, a registry or a host is behind one of the
//! [`interfaces`]. This crate doesn't depend on any crate that implements them.

pub mod interfaces;

mod model;
mod plan;
mod versions;

pub use model::{Bump, Change, Note, Problem, Release, Text};
pub use plan::{Plan, PlanInput};
pub use versions::{SemanticVersions, VersionScheme};
