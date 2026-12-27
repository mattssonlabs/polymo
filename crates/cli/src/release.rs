use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::Subcommand;
use polymo_release::{Bump, Plan, ProjectBump, Release, ReleaseTool, ValidationError};

use crate::config::Setup;

#[derive(Subcommand)]
pub enum Command {
    /// Adds a note about a change
    Add {
        /// Who will notice it, like `web=minor` or `admin=none`
        #[arg(required = true, value_name = "PROJECT=TYPE")]
        changes: Vec<String>,
        /// What people will notice. Empty if they won't notice anything
        #[arg(short, long, default_value = "")]
        message: String,
    },
    /// Finds what has to be fixed in a pull request, like a missing note
    Validate {
        /// What to compare with, instead of the main branch
        #[arg(long)]
        since: Option<String>,
    },
    /// Shows what the waiting notes will release
    Status,
    /// Writes the new versions and changelogs
    Version,
}

fn print(releases: &[Release]) {
    for Release { project, version, bump, .. } in releases {
        println!("{} {version} ({})", project.id(), bump.name());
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
                Ok(ProjectBump { project: workspace.get(name)?, bump: Bump::parse(bump)? })
            };
            let bumps = changes.iter().map(parse).collect::<Result<Vec<_>>>()?;
            println!("{}", config.notes.add(&workspace, &bumps, message.trim())?);
        }
        Command::Validate { since } => {
            let issues = tool.validate(since.as_deref())?;
            if !issues.is_empty() {
                return Err(ValidationError { issues }.into());
            }
        }
        Command::Status => {
            let Plan { releases, .. } = tool.plan()?;
            print(&releases);
        }
        Command::Version => print(&tool.version()?),
    }
    Ok(ExitCode::SUCCESS)
}
