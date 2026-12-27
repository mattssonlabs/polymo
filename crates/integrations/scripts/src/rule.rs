use std::collections::BTreeMap;

use anyhow::Result;
use polymo_release::{
    Bump, Note, Problem,
    interfaces::{PullRequestChange, Rule},
};
use serde_json::{Value, json};

use crate::ask;

/// A rule of the repo itself. Its script answers `checkPullRequest` with a list of
/// `{ message, help }`, which is empty when everything is fine.
///
/// The input has `projects`, `files` and `notes`. Every note has a `file`, a `text`, the `changes`
/// by project, and `isNew` if it's part of the pull request.
pub struct ScriptRule {
    pub command: Vec<String>,
}

impl Rule for ScriptRule {
    fn check(&self, change: &PullRequestChange) -> Result<Vec<Problem>> {
        let workspace = change.workspace;
        let describe = |note: &Note| -> Value {
            let changes: BTreeMap<_, _> = note
                .changes
                .iter()
                .map(|change| {
                    (workspace.name_of(change.project), change.bump.map_or("none", Bump::name))
                })
                .collect();
            json!({
                "file": note.file,
                "text": note.text,
                "changes": changes,
                "isNew": change.files.contains(&note.file),
            })
        };
        let input = json!({
            "projects": workspace.projects(),
            "files": change.files,
            "notes": change.notes.iter().map(describe).collect::<Vec<_>>(),
        });
        ask(&self.command, &workspace.root, "checkPullRequest", input)
    }
}
