use std::{env, process::ExitCode};

use anyhow::Result;
use clap::{Parser, Subcommand};

mod config;
mod graph;
mod release;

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
    /// Shows the projects in the repo and their dependencies
    Graph(graph::Command),
    /// Turns notes about changes into new versions, changelogs and published packages
    #[command(subcommand)]
    Release(release::Command),
}

fn run() -> Result<ExitCode> {
    let Arguments { part } = Arguments::parse();
    let config = config::load(&env::current_dir()?)?;
    match part {
        Part::Graph(command) => graph::run(&command, &config),
        Part::Release(command) => release::run(&command, config),
    }
}

fn main() -> ExitCode {
    run().unwrap_or_else(|error| {
        eprintln!("{error:#}");
        ExitCode::FAILURE
    })
}
