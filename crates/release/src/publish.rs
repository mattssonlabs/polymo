use std::collections::BTreeMap;

use anyhow::Error;
use polymo_workspace::{Project, Workspace};

use crate::{
    Release,
    interfaces::{Target, TargetContext},
};

/// What happened to a release on one target.
pub struct Published<'a> {
    pub release: &'a Release<'a>,
    pub target: &'a dyn Target,
    pub outcome: Outcome,
}

pub enum Outcome {
    /// It already had this version.
    There,
    Published,
    /// It doesn't have this version yet, in a dry run.
    Missing,
    Failed(Error),
    /// Not tried, because of a target before it or a project that it uses.
    Skipped {
        because: String,
    },
}

pub struct PublishInput<'a> {
    pub workspace: &'a Workspace,
    /// In the order of [`Workspace::sorted_by_use`].
    pub releases: &'a [Release<'a>],
    pub targets_of: &'a dyn Fn(&Project) -> Vec<&'a dyn Target>,
    pub context: TargetContext<'a>,
    /// Only finds out what's missing.
    pub dry_run: bool,
}

/// Publishes what isn't there yet. Running it again after a failure continues where it stopped,
/// because it asks every target instead of keeping its own list of what's done.
pub fn publish(input: &PublishInput, on_result: &mut dyn FnMut(&Published)) {
    /// Why projects that use this one can't be published.
    type Blocked<'a> = BTreeMap<&'a Project, String>;
    let mut blocked = Blocked::new();

    for project in input.workspace.sorted_by_use() {
        let mut because = blocked.get(project).cloned();
        for release in input.releases.iter().filter(|release| release.project == project) {
            for target in (input.targets_of)(project) {
                let outcome = match &because {
                    Some(because) => Outcome::Skipped { because: because.clone() },
                    None => publish_to(target, release, input),
                };
                if matches!(outcome, Outcome::Failed(_)) {
                    because = Some(format!("{} failed on {}", release.tag, target.id()));
                }
                on_result(&Published { release, target, outcome });
            }
        }
        if let Some(because) = because {
            for user in input.workspace.users_of(project) {
                blocked.insert(user, because.clone());
            }
        }
    }
}

fn publish_to(target: &dyn Target, release: &Release, input: &PublishInput) -> Outcome {
    match target.has(release, &input.context) {
        Ok(true) => return Outcome::There,
        Ok(false) if input.dry_run => return Outcome::Missing,
        Ok(false) => {}
        Err(error) => return Outcome::Failed(error),
    }
    match target.publish(release, &input.context) {
        Ok(()) => Outcome::Published,
        // The connection can break after the registry has accepted a version
        Err(error) => match target.has(release, &input.context) {
            Ok(true) => Outcome::Published,
            _ => Outcome::Failed(error),
        },
    }
}
