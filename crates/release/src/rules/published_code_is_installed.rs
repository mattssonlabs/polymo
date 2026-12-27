use anyhow::Result;

use crate::{
    Problem,
    interfaces::{PullRequestChange, Rule},
};

/// Fails when a project that isn't published uses the code of a published one directly. It would
/// get every change right away, instead of when it moves to a new version.
pub struct PublishedCodeIsInstalled;

impl Rule for PublishedCodeIsInstalled {
    fn check(&self, change: &PullRequestChange) -> Result<Vec<Problem>> {
        let workspace = change.workspace;
        let mut problems = vec![];
        for library in workspace.projects().iter().filter(|project| project.is_published()) {
            for user in workspace.users_of(library).filter(|user| !user.is_published()) {
                let (user, library) = (workspace.name_of(user), workspace.name_of(library));
                problems.push(Problem::new(
                    format!("{user} uses the code of {library} in this repo."),
                    "Use a published version of it instead.",
                ));
            }
        }
        Ok(problems)
    }
}
