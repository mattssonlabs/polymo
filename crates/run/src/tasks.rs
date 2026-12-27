use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Result, bail};
use globset::Glob;
use polymo_workspace::{Project, Workspace};

use crate::{Scope, Task, TaskSource};

/// Every folder's tasks. They belong to a folder instead of a project, because a folder can have a
/// project in two languages, and its tasks should still only run once.
pub struct Tasks<'a> {
    pub workspace: &'a Workspace,
    folders: BTreeMap<String, BTreeMap<String, Task>>,
}

fn matches(project: &Project, pattern: &str) -> Result<bool> {
    let is_folder = || Ok::<_, anyhow::Error>(Glob::new(pattern)?.compile_matcher());
    Ok(project.ecosystem == pattern
        || project.name == pattern
        || is_folder()?.is_match(&project.path))
}

impl<'a> Tasks<'a> {
    pub fn load(workspace: &'a Workspace, source: &dyn TaskSource) -> Result<Self> {
        let projects = workspace.projects();
        let mut paths: BTreeSet<&str> = projects.iter().map(|p| p.path.as_str()).collect();
        paths.insert(".");
        let paths: Vec<_> = paths.into_iter().collect();
        let mut own: BTreeMap<String, BTreeMap<String, Task>> =
            paths.iter().map(|path| ((*path).to_owned(), BTreeMap::new())).collect();
        let mut shared = own.clone();
        for list in source.find_tasks(&workspace.root, &paths)? {
            let (folders, all) = match &list.scope {
                Scope::Folder(folder) => (BTreeSet::from([folder.as_str()]), &mut own),
                Scope::Projects(patterns) => {
                    let mut found = BTreeSet::new();
                    for pattern in patterns {
                        let before = found.len();
                        for project in projects {
                            // The root has every other project in it, so a task like "run the
                            // tests in this folder" would run all of them again
                            let is_root = project.path == "." && pattern != ".";
                            if !is_root && matches(project, pattern)? {
                                found.insert(project.path.as_str());
                            }
                        }
                        if found.len() == before {
                            bail!(
                                "No project is called {pattern}, or has it as language or folder."
                            );
                        }
                    }
                    (found, &mut shared)
                }
            };
            for folder in folders {
                for task in &list.tasks {
                    let tasks = all.get_mut(folder).expect("every folder is there");
                    if let Some(other) = tasks.insert(task.name.clone(), task.clone()) {
                        bail!(
                            "{folder} has two tasks called {}, from {} and {}.",
                            task.name,
                            other.written_in,
                            task.written_in,
                        );
                    }
                }
            }
        }
        // A folder's own task replaces the whole shared one
        for (folder, tasks) in own {
            shared.get_mut(&folder).expect("both have every folder").extend(tasks);
        }
        Ok(Self { workspace, folders: shared })
    }

    /// Every folder that has tasks, with those tasks.
    pub fn folders(&self) -> impl Iterator<Item = (&str, impl Iterator<Item = &Task>)> {
        let with_tasks = self.folders.iter().filter(|(_, tasks)| !tasks.is_empty());
        with_tasks.map(|(folder, tasks)| (folder.as_str(), tasks.values()))
    }

    pub fn get(&self, folder: &str, task: &str) -> Option<&Task> {
        self.folders.get(folder)?.get(task)
    }

    /// The projects in a folder, or the folder itself if there are none.
    pub fn name_of(&self, folder: &str) -> String {
        let projects = self.workspace.projects().iter().filter(|project| project.path == folder);
        let names: BTreeSet<_> = projects.map(|project| self.workspace.name_of(project)).collect();
        match (names.is_empty(), folder) {
            (false, _) => names.into_iter().collect::<Vec<_>>().join("+"),
            (true, ".") => "repo".into(),
            (true, _) => folder.into(),
        }
    }

    /// The closest folders with this task among the ones a folder uses. It looks past projects
    /// that don't have the task, because what those use still has to be ready.
    pub fn used_with(&self, folder: &str, task: &str) -> BTreeSet<&str> {
        let mut found = BTreeSet::new();
        let mut seen = BTreeSet::from([folder.to_owned()]);
        let mut waiting = vec![folder.to_owned()];
        while let Some(user) = waiting.pop() {
            for used in self.workspace.projects() {
                let is_used = self.workspace.users_of(used).any(|project| project.path == user);
                if !is_used || !seen.insert(used.path.clone()) {
                    continue;
                }
                if self.get(&used.path, task).is_some() {
                    found.insert(used.path.as_str());
                } else {
                    waiting.push(used.path.clone());
                }
            }
        }
        found
    }
}
