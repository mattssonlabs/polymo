use anyhow::{Context, Result};
use polymo_release::{
    Release,
    interfaces::{Target, TargetContext},
};
use polymo_support::Run;
use polymo_workspace::Project;
use relative_path::RelativePathBuf;

/// Runs a command in a project's folder, for example to deploy a website. The command itself can't
/// be asked if it already ran, so a ref in the repo marks every version it succeeded for. After a
/// failure, it runs again.
pub struct CommandTarget {
    pub id: String,
    /// The folders of the projects it's for.
    pub projects: Vec<RelativePathBuf>,
    pub command: Vec<String>,
}

impl CommandTarget {
    fn get_ref(&self, release: &Release) -> String {
        format!("refs/polymo/{}/{}", self.id, release.tag)
    }
}

impl Target for CommandTarget {
    fn id(&self) -> &str {
        &self.id
    }

    fn accepts(&self, project: &Project) -> bool {
        self.projects.contains(&project.path)
    }

    fn has(&self, release: &Release, context: &TargetContext) -> Result<bool> {
        context.repository.has_ref(&self.get_ref(release))
    }

    fn publish(&self, release: &Release, context: &TargetContext) -> Result<()> {
        let (program, args) = self
            .command
            .split_first()
            .with_context(|| format!("{} has an empty command.", self.id))?;
        Run::new(program, &release.project.path.to_logical_path(context.root))
            .args(args)
            .env("POLYMO_PROJECT", &release.project.name)
            .env("POLYMO_VERSION", release.version.as_str())
            .output()?;
        context.repository.push_ref(&self.get_ref(release), context.commit)
    }
}
