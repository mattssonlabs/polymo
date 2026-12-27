use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    thread,
};

use anyhow::{Context, Result, anyhow, bail};
use relative_path::RelativePath;

use crate::{Ecosystem, Link, LinkSource, Project, ProjectId};

/// Finds a project by its name, by `ecosystem:name` when several languages have the same name, or by
/// its folder.
pub fn find_project<'a>(projects: &'a [Project], reference: &str) -> Result<&'a Project> {
    let find = |matches: &dyn Fn(&Project) -> bool| -> Vec<&Project> {
        projects.iter().filter(|project| matches(project)).collect()
    };
    let mut found = find(&|project| {
        project.name.as_str() == reference || project.id().to_string() == reference
    });
    if found.is_empty() {
        found = find(&|project| project.path == reference);
    }
    match found[..] {
        [project] => Ok(project),
        [] => bail!("There's no project called {reference}."),
        _ => {
            let ids: Vec<_> = found.iter().map(|project| project.id().to_string()).collect();
            bail!("{reference} can be {}. Write which one.", ids.join(" or "))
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
    /// Every project after the ones it uses, by index.
    sorted: Vec<usize>,
}

/// Projects that use each other, by index. Each uses the next one, and the last uses the first.
struct Circle(Vec<usize>);

/// Puts every project after the ones it uses.
fn sort_by_use(users: &[BTreeSet<usize>]) -> Result<Vec<usize>, Circle> {
    fn visit(
        index: usize,
        users: &[BTreeSet<usize>],
        path: &mut Vec<usize>,
        sorted: &mut Vec<usize>,
    ) -> Result<(), Circle> {
        if sorted.contains(&index) {
            return Ok(());
        }
        if let Some(start) = path.iter().position(|other| *other == index) {
            return Err(Circle(path[start..].iter().rev().copied().collect()));
        }
        path.push(index);
        for user in users[index].iter().rev() {
            visit(*user, users, path, sorted)?;
        }
        path.pop();
        sorted.push(index);
        Ok(())
    }

    let mut sorted = vec![];
    for index in (0..users.len()).rev() {
        visit(index, users, &mut vec![], &mut sorted)?;
    }
    sorted.reverse();
    Ok(sorted)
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
            for project in &found {
                if let Some(version) = &project.version {
                    ecosystem.validate_version(version).with_context(|| {
                        format!("{} has the version {version}, which isn't valid", project.id())
                    })?;
                }
            }
            projects.extend(found);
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
            if let Some(other) = indexes.insert(project.id(), index) {
                bail!(
                    "{} and {} are both called {}. Rename one of them.",
                    projects[other].path,
                    project.path,
                    project.id(),
                );
            }
        }
        let mut users = vec![BTreeSet::new(); projects.len()];
        for (index, project) in projects.iter().enumerate() {
            for name in &project.uses {
                let id = ProjectId { ecosystem: project.ecosystem.clone(), name: name.clone() };
                // Python projects can list themselves, to combine their optional dependencies
                if let Some(used) = indexes.get(&id)
                    && *used != index
                {
                    users[*used].insert(index);
                }
            }
        }
        for source in links {
            for Link { user, used } in source.find_links(&root, &projects)? {
                users[indexes[&used.id()]].insert(indexes[&user.id()]);
            }
        }
        let sorted = sort_by_use(&users).map_err(|Circle(indexes)| {
            let ids: Vec<_> =
                indexes.iter().map(|index| projects[*index].id().to_string()).collect();
            anyhow!(
                "{} uses {}. Projects can't use each other in a circle. Move what they share into another project.",
                ids.join(" uses "),
                ids[0],
            )
        })?;
        Ok(Self { root, projects, users, sorted })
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
        if same.count() > 1 { project.id().to_string() } else { project.name.to_string() }
    }

    /// The project that a file belongs to. More than one if they share a folder.
    pub fn owners_of(&self, file: &RelativePath) -> Vec<&Project> {
        let depth = |project: &Project| project.path.normalize().components().count();
        let is_owner = |project: &&Project| file.starts_with(project.path.normalize());
        let owners = || self.projects.iter().filter(is_owner);
        let deepest = owners().map(depth).max();
        owners().filter(|project| Some(depth(project)) == deepest).collect()
    }

    /// Puts every project after the ones it uses.
    pub fn sorted_by_use(&self) -> Vec<&Project> {
        self.sorted.iter().map(|index| &self.projects[*index]).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::{DeclaredLinks, EcosystemId, Version, Visibility};

    fn project(ecosystem: &'static str, name: &str, path: &str, uses: &[&str]) -> Project {
        Project {
            path: path.into(),
            ecosystem: ecosystem.into(),
            name: name.into(),
            version: Some("1.0.0".into()),
            visibility: Some(Visibility::Private),
            uses: uses.iter().map(|name| (*name).into()).collect(),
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
    fn refuses_projects_that_use_each_other_in_a_circle() {
        let projects = vec![
            project("node", "web", "apps/web", &["ui"]),
            project("node", "ui", "packages/ui", &["icons"]),
            project("node", "icons", "packages/icons", &["ui"]),
        ];
        let error = Workspace::new("/repo".into(), projects, &[]).unwrap_err().to_string();
        assert!(error.starts_with("node:icons uses node:ui uses node:icons."), "{error}");
    }

    #[test]
    fn refuses_a_version_that_its_ecosystem_does_not_know() {
        struct Node(EcosystemId);
        impl Ecosystem for Node {
            fn id(&self) -> &EcosystemId {
                &self.0
            }

            fn find_projects(&self, _root: &Path) -> Result<Vec<Project>> {
                let web = project("node", "web", "apps/web", &[]);
                Ok(vec![Project { version: Some("1.0".into()), ..web }])
            }

            fn validate_version(&self, _version: &Version) -> Result<()> {
                bail!("It needs three parts")
            }
        }
        let error = Workspace::load("/repo".into(), &[&Node("node".into())], &[]).unwrap_err();
        assert_eq!(error.to_string(), "node:web has the version 1.0, which isn't valid");
    }

    #[test]
    fn a_project_can_list_itself() {
        let projects = vec![project("python", "dates", "packages/dates", &["dates"])];
        let workspace = Workspace::new("/repo".into(), projects, &[]).unwrap();
        assert_eq!(names(workspace.users_of(&workspace.projects()[0])), [] as [&str; 0]);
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
        assert_eq!(names(workspace.owners_of("apps/web/src/index.ts".as_ref())), ["web"]);
        assert_eq!(names(workspace.owners_of("apps/website/index.ts".as_ref())), [] as [&str; 0]);
    }

    #[test]
    fn a_project_in_the_root_gets_the_files_of_no_other_project() {
        let projects =
            vec![project("node", "site", ".", &[]), project("node", "ui", "packages/ui", &[])];
        let workspace = Workspace::new("/repo".into(), projects, &[]).unwrap();
        assert_eq!(names(workspace.owners_of("src/index.ts".as_ref())), ["site"]);
        assert_eq!(names(workspace.owners_of("packages/ui/index.ts".as_ref())), ["ui"]);
    }
}
