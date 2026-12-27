use std::{collections::BTreeMap, path::PathBuf};

use anyhow::{Context, Result, bail};

use crate::{Requirement, Task, Tasks, Whose};

/// One task in one folder.
pub struct Step<'a> {
    pub name: String,
    pub folder: PathBuf,
    pub task: &'a Task,
    /// The steps that have to succeed first, by index.
    pub after: Vec<usize>,
    /// Whether someone asked for it, instead of another task requiring it.
    pub requested: bool,
}

/// Everything that has to run, with each step after the ones it needs.
pub struct Plan<'a> {
    pub steps: Vec<Step<'a>>,
}

struct Planner<'a> {
    tasks: &'a Tasks<'a>,
    steps: Vec<Step<'a>>,
    /// By folder and task, so that nothing runs twice. `None` while finding what it needs.
    indexes: BTreeMap<(String, String), Option<usize>>,
}

impl Planner<'_> {
    fn add(&mut self, folder: &str, name: &str) -> Result<usize> {
        let step = format!("{} {name}", self.tasks.name_of(folder));
        let key = (folder.to_owned(), name.to_owned());
        match self.indexes.get(&key) {
            Some(Some(index)) => return Ok(*index),
            Some(None) => bail!("{step} requires itself."),
            None => {}
        }
        let task = self.tasks.get(folder, name).with_context(|| {
            format!("{} has no task called {name}.", self.tasks.name_of(folder))
        })?;
        self.indexes.insert(key.clone(), None);
        let mut after = vec![];
        for Requirement { task: required, whose } in &task.requires {
            let folders = match whose {
                Whose::Own => vec![folder],
                Whose::UsedProjects => self.tasks.used_with(folder, required).into_iter().collect(),
                Whose::Project(name) => vec![self.tasks.workspace.get(name)?.path.as_str()],
            };
            for other in folders {
                after.push(
                    self.add(other, required)
                        .with_context(|| format!("{step} ({})", task.written_in))?,
                );
            }
        }
        let folder = self.tasks.workspace.root.join(folder);
        self.steps.push(Step { name: step, folder, task, after, requested: false });
        let index = self.steps.len() - 1;
        self.indexes.insert(key, Some(index));
        Ok(index)
    }
}

impl<'a> Plan<'a> {
    /// Plans these tasks in these folders. Skips a folder that doesn't have a task, unless none do.
    pub fn new(tasks: &'a Tasks<'a>, names: &[String], folders: &[&str]) -> Result<Self> {
        let mut planner = Planner { tasks, steps: vec![], indexes: BTreeMap::new() };
        for name in names {
            let with_task: Vec<_> =
                folders.iter().filter(|folder| tasks.get(folder, name).is_some()).collect();
            if with_task.is_empty() {
                bail!("There's no task called {name} here.");
            }
            for folder in with_task {
                let index = planner.add(folder, name)?;
                planner.steps[index].requested = true;
            }
        }
        Ok(Self { steps: planner.steps })
    }
}
