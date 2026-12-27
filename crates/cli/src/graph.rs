use std::process::ExitCode;

use anyhow::Result;
use clap::{Args, ValueEnum};
use polymo_workspace::{Project, ProjectId, Workspace};

use crate::config::Setup;

#[derive(Args)]
pub struct Command {
    /// How to show it
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    /// A line for every project
    Text,
    /// A diagram that GitHub can show in Markdown
    Mermaid,
}

fn to_text(workspace: &Workspace) -> String {
    let ids: Vec<_> = workspace.projects().map(|project| project.id().to_string()).collect();
    let width = ids.iter().map(|id| id.chars().count()).max().unwrap_or_default();
    let lines = workspace.projects().zip(&ids).map(|(project, id)| {
        if project.dependencies.is_empty() {
            return format!("{id}\n");
        }
        let dependencies: Vec<_> = project.dependencies.iter().map(ProjectId::to_string).collect();
        format!("{id:width$}  depends on {}\n", dependencies.join(", "))
    });
    lines.collect()
}

/// Every arrow goes from a project to one of its dependencies.
fn to_mermaid(workspace: &Workspace) -> String {
    let ids: Vec<_> = workspace.projects().map(Project::id).collect();
    // Mermaid doesn't allow every character of a project's id in its own
    let node_of = |id: &ProjectId| {
        let index = ids.iter().position(|other| other == id);
        format!("p{}", index.expect("the project should be in the workspace"))
    };
    let mut lines = vec!["graph TD".to_string()];
    for id in &ids {
        let text = id.to_string().replace('"', "#quot;");
        lines.push(format!("    {}[\"{text}\"]", node_of(id)));
    }
    for project in workspace.projects() {
        for dependency in &project.dependencies {
            lines.push(format!("    {} --> {}", node_of(&project.id()), node_of(dependency)));
        }
    }
    lines.join("\n") + "\n"
}

pub fn run(command: &Command, setup: &Setup) -> Result<ExitCode> {
    let workspace = setup.load_workspace()?;
    match command.format {
        Format::Text => print!("{}", to_text(&workspace)),
        Format::Mermaid => print!("{}", to_mermaid(&workspace)),
    }
    Ok(ExitCode::SUCCESS)
}
