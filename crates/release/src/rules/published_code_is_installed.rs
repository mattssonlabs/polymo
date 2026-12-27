use anyhow::Result;
use polymo_workspace::{Project, Visibility};

use crate::{
    ValidationIssue,
    interfaces::{Rule, RuleInput},
};

/// Fails when a private project depends on the code of a public one directly. It would get every
/// change right away, instead of when it moves to a new version.
pub struct PublishedCodeIsInstalled;

impl Rule for PublishedCodeIsInstalled {
    fn validate(&self, input: &RuleInput) -> Result<Vec<ValidationIssue>> {
        let workspace = input.workspace;
        let is_public = |project: &&Project| project.visibility == Some(Visibility::Public);
        let mut issues = vec![];
        for library in workspace.projects().filter(is_public) {
            for dependent in workspace.dependents_of(library).filter(|project| !is_public(project))
            {
                let message = format!(
                    "{} depends on the code of {} in this repo.",
                    dependent.id(),
                    library.id(),
                );
                let help = "Install a published version of it instead.";
                issues.push(ValidationIssue::new(message).with_help(help));
            }
        }
        Ok(issues)
    }
}
