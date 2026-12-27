use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::Subcommand;
use polymo_release::{
    Bump, Outcome, Plan, ProjectBump, Published, PullRequestUpdate, Release, ReleaseTool,
    ValidationError,
};
use serde_json::json;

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
    /// Shows the release notes that a pull request adds
    Preview {
        /// What to compare with, instead of the main branch
        #[arg(long)]
        since: Option<String>,
        /// Writes them as a comment on this pull request instead
        #[arg(long, value_name = "NUMBER")]
        comment: Option<u64>,
    },
    /// Shows what the waiting notes will release
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Writes the new versions and changelogs
    Version,
    /// Creates or updates the pull request that releases everything
    PullRequest,
    /// Publishes what isn't published yet
    Publish {
        /// Only shows what's missing
        #[arg(long)]
        dry_run: bool,
    },
}

fn print(releases: &[Release]) {
    for Release { project, version, bump, .. } in releases {
        println!("{} {version} ({})", project.id(), bump.name());
    }
}

fn print_result(Published { release, target, outcome }: &Published) {
    let line = format!("{} on {}", release.tag, target.id());
    match outcome {
        Outcome::There => {}
        Outcome::Published => println!("{line}: published"),
        Outcome::Missing => println!("{line}: missing"),
        Outcome::Failed(error) => eprintln!("{line}: failed\n{error:#}"),
        Outcome::Skipped { because } => println!("{line}: skipped, because {because}"),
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
        Command::Preview { since, comment: None } => print!("{}", tool.preview(since.as_deref())?),
        Command::Preview { since, comment: Some(number) } => {
            tool.comment(*number, since.as_deref())?;
        }
        Command::Status { json } => {
            let Plan { releases, .. } = tool.plan()?;
            if *json {
                let waiting: Vec<_> = releases
                    .iter()
                    .map(
                        |release| json!({ "project": release.project, "version": release.version }),
                    )
                    .collect();
                // `publish` only runs on the commit of a release
                println!("{}", json!({ "isRelease": tool.is_release()?, "waiting": waiting }));
            } else {
                print(&releases);
            }
        }
        Command::Version => print(&tool.version()?),
        Command::PullRequest => match tool.save_pull_request()? {
            PullRequestUpdate::Saved { url } => println!("{url}"),
            PullRequestUpdate::NothingToRelease => println!("Nothing is waiting for a release."),
            PullRequestUpdate::Outdated => {
                println!("The main branch has newer commits, so the pull request stays as it was.");
            }
        },
        Command::Publish { dry_run } => {
            if !tool.publish(*dry_run, &mut print_result)? && !dry_run {
                eprintln!("The release isn't complete. Run this again to continue it.");
                return Ok(ExitCode::FAILURE);
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
