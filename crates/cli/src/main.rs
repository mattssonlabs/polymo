use std::{env, process::ExitCode};

use anyhow::Result;
use clap::{Parser, Subcommand};

mod config;
mod release;
mod run;

/// Tools for repositories with projects in several languages
#[derive(Parser)]
#[command(name = "polymo", version, arg_required_else_help = true)]
struct Arguments {
    #[command(subcommand)]
    part: Part,
}

/// Every part of Polymo.
#[derive(Subcommand)]
enum Part {
    /// Turns notes about changes into new versions, changelogs and published packages
    #[command(subcommand)]
    Release(release::Command),
    /// Runs tasks that are written in the documentation
    Run(run::Command),
}

fn run() -> Result<ExitCode> {
    let Arguments { part } = Arguments::parse();
    let config = config::load(&env::current_dir()?)?;
    match part {
        Part::Release(command) => release::run(&command, config),
        Part::Run(command) => run::run(&command, &config),
    }
}

fn main() -> ExitCode {
    run().unwrap_or_else(|error| {
        eprintln!("{error:#}");
        ExitCode::FAILURE
    })
}
