//! Polymo Release. Turns notes about changes into new versions, changelogs and published packages.
//!
//! Everything that depends on a language, a registry or a host is behind one of the
//! [`interfaces`]. This crate doesn't depend on any crate that implements them.

pub mod interfaces;
pub mod rules;
pub mod targets;

mod changelog;
mod ledger;
mod model;
mod plan;
mod publish;
mod text;
mod tool;
mod versions;

pub use changelog::{ByType, Format};
pub use ledger::LEDGER_FILE;
pub use model::{Bump, Change, Note, Problem, Problems, Release, Text};
pub use plan::Plan;
pub use publish::{Outcome, Published};
pub use tool::{Config, ReleaseTool};
pub use versions::{SemanticVersions, VersionScheme};
