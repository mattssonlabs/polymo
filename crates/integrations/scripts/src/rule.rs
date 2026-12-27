use std::collections::BTreeMap;

use anyhow::Result;
use polymo_release::{
    Bump, Change, ProjectBump, ValidationIssue,
    interfaces::{Rule, RuleInput},
};
use serde_json::{Value, json};

use crate::ask;

/// A rule of the repo itself. Its script answers `validatePullRequest` with a list of
/// `{ message, help }`, which is empty when everything is fine. `help` is optional.
///
/// The input has `projects`, `files` and `changes`. Every change has a `file`, a `description`, the
/// `bumps` by project, and `isNew` if it's part of the pull request.
pub struct ScriptRule {
    pub command: Vec<String>,
}

impl Rule for ScriptRule {
    fn validate(&self, input: &RuleInput) -> Result<Vec<ValidationIssue>> {
        let workspace = input.workspace;
        let describe = |change: &Change| -> Value {
            let name = |bump: Option<Bump>| bump.map_or("none", Bump::name);
            let bumps = change.bumps.iter();
            let bumps: BTreeMap<_, _> = bumps
                .map(|ProjectBump { project, bump }| (project.id().to_string(), name(*bump)))
                .collect();
            json!({
                "file": change.file,
                "description": change.description,
                "bumps": bumps,
                "isNew": input.files.contains(&change.file),
            })
        };
        let input = json!({
            "projects": workspace.projects().collect::<Vec<_>>(),
            "files": input.files,
            "changes": input.changes.iter().map(describe).collect::<Vec<_>>(),
        });
        ask(&self.command, &workspace.root, "validatePullRequest", input)
    }
}
