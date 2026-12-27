use std::{collections::BTreeMap, env, process::ExitCode, sync::Mutex, time::Instant};

use anyhow::Result;
use clap::Args;
use polymo_run::{Outcome, Plan, Tasks, execute};

use crate::config::Setup;

#[derive(Args)]
pub struct Command {
    /// What to run. Shows every task if you leave it out
    tasks: Vec<String>,
    /// Only in these projects, instead of everything in the current folder
    #[arg(long = "in", value_name = "PROJECT")]
    projects: Vec<String>,
    /// Only shows what would run
    #[arg(long)]
    dry_run: bool,
    /// What the tasks get as `"$@"`
    #[arg(last = true)]
    args: Vec<String>,
}

/// The folders that someone means: the projects they name, or else everything in the current
/// folder, or else the project that the current folder is in.
fn find_folders<'a>(tasks: &'a Tasks, projects: &[String]) -> Result<Vec<&'a str>> {
    if !projects.is_empty() {
        return projects.iter().map(|name| Ok(tasks.workspace.get(name)?.path.as_str())).collect();
    }
    let here = env::current_dir()?.canonicalize()?;
    let root = tasks.workspace.root.canonicalize()?;
    let all: Vec<_> = tasks.folders().map(|(folder, _)| folder).collect();
    // Joining "." adds nothing, so the root is only in itself
    let inside: Vec<_> =
        all.iter().filter(|folder| root.join(folder).starts_with(&here)).copied().collect();
    if !inside.is_empty() {
        return Ok(inside);
    }
    let around = all.into_iter().filter(|folder| here.starts_with(root.join(folder)));
    Ok(around.max_by_key(|folder| folder.len()).into_iter().collect())
}

pub fn run(command: &Command, setup: &Setup) -> Result<ExitCode> {
    let workspace = setup.load_workspace()?;
    let tasks = Tasks::load(&workspace, setup.tasks.as_ref())?;
    let folders = find_folders(&tasks, &command.projects)?;
    if command.tasks.is_empty() {
        for (folder, list) in tasks.folders().filter(|(folder, _)| folders.contains(folder)) {
            println!("{}", tasks.name_of(folder));
            for task in list {
                println!("  {:<8} {:<48} {}", task.name, task.description, task.written_in);
            }
        }
        return Ok(ExitCode::SUCCESS);
    }
    let plan = Plan::new(&tasks, &command.tasks, &folders)?;
    if command.dry_run {
        for (index, step) in plan.steps.iter().enumerate() {
            let after: Vec<_> = step.after.iter().map(|it| (it + 1).to_string()).collect();
            let after = if after.is_empty() {
                String::new()
            } else {
                format!("after {}", after.join(", "))
            };
            println!("{:>2}  {:<24} {after}", index + 1, step.name);
        }
        return Ok(ExitCode::SUCCESS);
    }
    let start = Instant::now();
    let requested = plan.steps.iter().filter(|step| step.requested).count();
    let printed = Mutex::new(BTreeMap::<String, String>::new());
    let outcomes = execute(&plan, setup.runner.as_ref(), &command.args, &|step, line| {
        if requested == 1 && step.requested {
            println!("{line}");
        } else {
            let mut printed = printed.lock().expect("printing doesn't panic");
            *printed.entry(step.name.clone()).or_default() += &format!("{line}\n");
        }
    })?;
    let printed = printed.into_inner()?;
    for (step, outcome) in plan.steps.iter().zip(&outcomes) {
        match outcome {
            Outcome::Succeeded => println!("✓ {}", step.name),
            Outcome::Skipped => println!("○ {} (skipped)", step.name),
            Outcome::Failed => {
                println!("✗ {} ({})", step.name, step.task.written_in);
                for line in printed.get(&step.name).into_iter().flat_map(|text| text.lines()) {
                    println!("    {line}");
                }
            }
        }
    }
    println!("{:.1}s", start.elapsed().as_secs_f32());
    let succeeded = outcomes.iter().all(|outcome| *outcome == Outcome::Succeeded);
    Ok(if succeeded { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}
