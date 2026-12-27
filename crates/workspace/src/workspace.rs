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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DeclaredLinks;

    fn project(ecosystem: &str, name: &str, path: &str, uses: &[&str]) -> Project {
        Project {
            path: path.into(),
            ecosystem: ecosystem.into(),
            name: name.into(),
            version: Some("1.0.0".into()),
            published: Some(false),
            uses: uses.iter().map(ToString::to_string).collect(),
        }
    }

    /// The website uses the Rust package `prices` through `ui`, which only the config knows.
    fn load() -> Workspace {
        let projects = vec![
            project("node", "web", "apps/web", &["ui"]),
            project("cargo", "api", "apps/api", &["prices"]),
            project("node", "ui", "packages/ui", &[]),
            project("cargo", "prices", "packages/prices", &[]),
        ];
        let links = DeclaredLinks(BTreeMap::from([("ui".into(), vec!["prices".into()])]));
        Workspace::new("/repo".into(), projects, &[Box::new(links)]).unwrap()
    }

    fn names<'a>(projects: impl IntoIterator<Item = &'a Project>) -> Vec<&'a str> {
        projects.into_iter().map(|project| project.name.as_str()).collect()
    }

    #[test]
    fn knows_who_uses_a_project() {
        let workspace = load();
        let users = |name| names(workspace.users_of(workspace.get(name).unwrap()));
        assert_eq!(users("prices"), ["api", "ui"]);
        assert_eq!(users("ui"), ["web"]);
        assert_eq!(users("web"), [] as [&str; 0]);
    }

    #[test]
    fn puts_projects_after_the_ones_they_use() {
        let workspace = load();
        let sorted = names(workspace.sorted_by_use());
        let index = |name| sorted.iter().position(|other| *other == name).unwrap();
        assert_eq!(sorted.len(), 4);
        assert!(index("prices") < index("api"), "{sorted:?}");
        assert!(index("prices") < index("ui"), "{sorted:?}");
        assert!(index("ui") < index("web"), "{sorted:?}");
    }

    #[test]
    fn asks_which_one_when_a_name_is_used_twice() {
        let projects = [("cargo", "crates/dates"), ("node", "packages/dates")]
            .map(|(ecosystem, path)| project(ecosystem, "dates", path, &[]));
        let workspace = Workspace::new("/repo".into(), projects.into(), &[]).unwrap();
        let error = workspace.get("dates").unwrap_err().to_string();
        assert_eq!(error, "dates can be cargo:dates or node:dates. Write which one.");
        let found = workspace.get("node:dates").unwrap();
        assert_eq!(found, workspace.get("packages/dates").unwrap());
        assert_eq!(workspace.name_of(found), "node:dates");
    }

    #[test]
    fn a_file_belongs_to_the_closest_project() {
        let workspace = load();
        assert_eq!(names(workspace.owners_of("apps/web/src/index.ts")), ["web"]);
        assert_eq!(names(workspace.owners_of("apps/website/index.ts")), [] as [&str; 0]);
    }
}
