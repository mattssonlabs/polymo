//! Lets a repo add its own ecosystems, rules and targets, without compiling anything.
//!
//! A script can be written in any language. Polymo starts it once per question, with a JSON object
//! on its standard input. The script prints its answer as JSON. If it fails, whatever it printed is
//! shown as the error.

use std::path::Path;

use anyhow::{Context, Result};
use polymo_support::Run;
use serde::{Serialize, de::DeserializeOwned};

mod command;
mod ecosystem;
mod rule;

pub use command::CommandTarget;
pub use ecosystem::ScriptEcosystem;
pub use rule::ScriptRule;

/// Goes up when a script written for an older version would no longer work.
const PROTOCOL: u32 = 1;

/// A question to a script, like `{ "protocol": 1, "method": "findProjects" }`.
#[derive(Serialize)]
struct Question<'a, T> {
    protocol: u32,
    method: &'a str,
    #[serde(flatten)]
    input: T,
}

fn ask<T: DeserializeOwned>(
    command: &[String],
    root: &Path,
    method: &str,
    input: impl Serialize,
) -> Result<T> {
    let name = command.join(" ");
    let (program, args) = command.split_first().context("A script has an empty command.")?;
    let question = serde_json::to_vec(&Question { protocol: PROTOCOL, method, input })?;
    let answer = Run::new(program, root).args(args).input(question).output()?;
    serde_json::from_str(&answer).with_context(|| {
        format!("`{name}` gave an answer to {method} that Polymo can't read: {answer}")
    })
}
