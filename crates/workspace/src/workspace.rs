use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    thread,
};

use anyhow::{Context, Result, bail};

use crate::{Ecosystem, Link, LinkSource, Project};

/// Finds a project by its name, by `ecosystem:name` when several languages have the same name, or by
/// its folder.
pub fn find_project<'a>(projects: &'a [Project], reference: &str) -> Result<&'a Project> {
    let find = |matches: &dyn Fn(&Project) -> bool| -> Vec<&Project> {
        projects.iter().filter(|project| matches(project)).collect()
    };
    let mut found = find(&|project| project.name == reference || project.key() == reference);
    if found.is_empty() {
        found = find(&|project| project.path == reference);
    }
    match found[..] {
        [project] => Ok(project),
        [] => bail!("There's no project called {reference}."),
        _ => {
            let keys: Vec<_> = found.iter().map(|project| project.key()).collect();
            bail!("{reference} can be {}. Write which one.", keys.join(" or "))
        }
    }
}

/// All projects in a repo, in every language.
#[derive(Debug)]
pub struct Workspace {
    pub root: PathBuf,
    projects: Vec<Project>,
    /// The projects that use a project, by index.
    users: Vec<BTreeSet<usize>>,
}

impl Workspace {
    /// Asks every ecosystem for its projects, and every source for links between them.
    pub fn load(
        root: PathBuf,
        ecosystems: &[&dyn Ecosystem],
        links: &[Box<dyn LinkSource>],
    ) -> Result<Self> {
        let found = thread::scope(|scope| {
            let searches: Vec<_> = ecosystems
                .iter()
                .map(|ecosystem| scope.spawn(|| ecosystem.find_projects(&root)))
                .collect();
            searches
                .into_iter()
                .map(|search| search.join().expect("finding projects doesn't panic"))
                .collect::<Vec<_>>()
        });
        let mut projects = vec![];
        for (ecosystem, found) in ecosystems.iter().zip(found) {
            let found = found.with_context(|| format!("Can't find {} projects", ecosystem.id()))?;
            projects.extend(
                found
                    .into_iter()
                    .map(|project| Project { ecosystem: ecosystem.id().into(), ..project }),
            );
        }
        Self::new(root, projects, links)
    }

    pub fn new(
        root: PathBuf,
        mut projects: Vec<Project>,
        links: &[Box<dyn LinkSource>],
    ) -> Result<Self> {
        projects.sort();
        let mut indexes = BTreeMap::new();
        for (index, project) in projects.iter().enumerate() {
            if let Some(other) = indexes.insert(project.key(), index) {
                bail!(
                    "{} and {} are both called {}. Rename one of them.",
                    projects[other].path,
                    project.path,
                    project.key(),
                );
            }
        }
        let mut users = vec![BTreeSet::new(); projects.len()];
        for (index, project) in projects.iter().enumerate() {
            for name in &project.uses {
                if let Some(used) = indexes.get(&format!("{}:{name}", project.ecosystem)) {
                    users[*used].insert(index);
                }
            }
        }
        for source in links {
            for Link { user, used } in source.find_links(&root, &projects)? {
                users[indexes[&used.key()]].insert(indexes[&user.key()]);
            }
        }
        Ok(Self { root, projects, users })
    }

    /// Every project, sorted by folder.
    pub fn projects(&self) -> &[Project] {
        &self.projects
    }

    /// The projects that have this project's code in them, without the ones further away.
    pub fn users_of(&self, project: &Project) -> impl Iterator<Item = &Project> {
        let index = self.projects.iter().position(|other| other == project);
        index.into_iter().flat_map(|index| &self.users[index]).map(|user| &self.projects[*user])
    }

    /// Finds a project like [`find_project`].
    pub fn get(&self, reference: &str) -> Result<&Project> {
        find_project(&self.projects, reference)
    }

    /// The shortest name that `get` finds this project by.
    pub fn name_of(&self, project: &Project) -> String {
        let same = self.projects.iter().filter(|other| other.name == project.name);
        if same.count() > 1 { project.key() } else { project.name.clone() }
    }

    /// The project that a file belongs to. More than one if they share a folder.
    pub fn owners_of(&self, file: &str) -> Vec<&Project> {
        let depth = |project: &Project| match project.path.as_str() {
            "." => Some(0),
            path => file.strip_prefix(path)?.starts_with('/').then_some(path.len()),
        };
        let closest = self.projects.iter().filter_map(depth).max();
        self.projects
            .iter()
            .filter(|project| closest.is_some() && depth(project) == closest)
            .collect()
    }

    /// Puts every project after the ones it uses.
    pub fn sorted_by_use(&self) -> Vec<&Project> {
        fn visit(
            index: usize,
            users: &[BTreeSet<usize>],
            visited: &mut [bool],
            sorted: &mut Vec<usize>,
        ) {
            if std::mem::replace(&mut visited[index], true) {
                return;
            }
            for user in users[index].iter().rev() {
                visit(*user, users, visited, sorted);
            }
            sorted.push(index);
        }
        let (mut visited, mut sorted) = (vec![false; self.projects.len()], vec![]);
        for index in (0..self.projects.len()).rev() {
            visit(index, &self.users, &mut visited, &mut sorted);
        }
        sorted.into_iter().rev().map(|index| &self.projects[index]).collect()
    }
}
