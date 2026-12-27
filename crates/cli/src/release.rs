use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::Subcommand;
use polymo_release::{Bump, Change, Plan, Problems, Release, ReleaseTool};
use polymo_workspace::Workspace;

use crate::config::Setup;

#[derive(Subcommand)]
pub enum Command {
    /// Adds a note about a change
    Add {
        /// Who will notice it, like `web=minor` or `admin=none`
        #[arg(required = true, value_name = "PROJECT=TYPE")]
        changes: Vec<String>,
        /// What people will notice. Empty if they won't notice anything
        #[arg(short, long)]
        message: String,
    },
    /// Checks the notes of a pull request
    Check {
        /// What to compare with, instead of the main branch
        #[arg(long)]
        since: Option<String>,
    },
    /// Shows what the waiting notes will release
    Status,
    /// Writes the new versions and changelogs
    Version,
}

fn print(releases: &[Release], workspace: &Workspace) {
    for Release { project, version, bump, .. } in releases {
        println!("{} {version} ({})", workspace.name_of(project), bump.name());
    }
}

pub fn run(command: &Command, setup: Setup) -> Result<ExitCode> {
    let workspace = setup.load_workspace()?;
    let config = setup.release;
    let tool = ReleaseTool::new(&workspace, &config)?;
    match command {
        Command::Add { changes, message } => {
            let parse = |change: &String| {
                let (name, bump) = change.rsplit_once('=').context("Write it like web=minor.")?;
                let bump = Bump::parse(bump)
                    .with_context(|| format!("{bump} has to be none, patch, minor or major."))?;
                Ok(Change { project: workspace.get(name)?, bump })
            };
            let changes = changes.iter().map(parse).collect::<Result<Vec<_>>>()?;
            println!("{}", config.notes.add(&workspace, &changes, message.trim())?);
        }
        Command::Check { since } => Problems::check(tool.check(since.as_deref())?)?,
        Command::Status => {
            let Plan { releases, problems, .. } = tool.plan()?;
            Problems::check(problems)?;
            print(&releases, &workspace);
        }
        Command::Version => print(&tool.version()?, &workspace),
    }
    Ok(ExitCode::SUCCESS)
}
