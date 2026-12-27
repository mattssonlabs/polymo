use std::collections::BTreeSet;

use anyhow::Result;

use crate::{
    ValidationIssue,
    interfaces::{Rule, RuleInput},
};

/// Fails when a note has a description, but leaves out a project that depends on one it lists. It
/// only reaches the projects in the list, so someone has to decide if people will notice it there.
pub struct NotesListDependents;

impl Rule for NotesListDependents {
    fn validate(&self, input: &RuleInput) -> Result<Vec<ValidationIssue>> {
        let workspace = input.workspace;
        let mut issues = vec![];
        for change in input.changes.iter().filter(|change| !change.description.is_empty()) {
            let listed: BTreeSet<_> =
                change.bumps.iter().map(|listed| listed.project.id()).collect();
            let released = change.bumps.iter().filter(|listed| listed.bump.is_some());
            let mut affected: BTreeSet<_> =
                released.map(|released| released.project.id()).collect();
            // Dependencies come first, so this also reaches the dependents of the projects it adds
            for project in workspace.sorted_by_dependency() {
                let mut dependencies = workspace.dependencies_of(project);
                if dependencies.any(|dependency| affected.contains(&dependency.id())) {
                    affected.insert(project.id());
                }
            }
            for project in workspace.projects().filter(|project| project.version.is_some()) {
                let id = project.id();
                if !affected.contains(&id) || listed.contains(&id) || input.held_back.contains(&id)
                {
                    continue;
                }
                let message = format!(
                    "{} doesn't list {id}, which depends on a project that it does list.",
                    change.file,
                );
                issues.push(ValidationIssue::new(message).with_help(format!(
                    "Add \"{id}\": patch if people will notice the change there, or \"{id}\": none if they won't.",
                )));
            }
        }
        Ok(issues)
    }
}
