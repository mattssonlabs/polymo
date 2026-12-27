use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    thread,
};

use anyhow::{Context, Result, anyhow, bail};
use relative_path::RelativePath;

use crate::{Dependency, DependencySource, Ecosystem, Project};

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
    /// The projects that depend on each project, by index.
    dependents: Vec<BTreeSet<usize>>,
    /// Every project after its dependencies, by index.
    sorted: Vec<usize>,
}

/// Projects that depend on each other, by index. Each depends on the next one, and the last on the
/// first.
struct Cycle(Vec<usize>);

/// Puts every project after its dependencies.
fn sort_by_dependency(dependents: &[BTreeSet<usize>]) -> Result<Vec<usize>, Cycle> {
    fn visit(
        index: usize,
        dependents: &[BTreeSet<usize>],
        path: &mut Vec<usize>,
        sorted: &mut Vec<usize>,
    ) -> Result<(), Cycle> {
        if sorted.contains(&index) {
            return Ok(());
        }
        if let Some(start) = path.iter().position(|other| *other == index) {
            return Err(Cycle(path[start..].iter().rev().copied().collect()));
        }
        path.push(index);
        for dependent in dependents[index].iter().rev() {
            visit(*dependent, dependents, path, sorted)?;
        }
        path.pop();
        sorted.push(index);
        Ok(())
    }

    let mut sorted = vec![];
    for index in (0..dependents.len()).rev() {
        visit(index, dependents, &mut vec![], &mut sorted)?;
    }
    sorted.reverse();
    Ok(sorted)
}

impl Workspace {
    /// Asks every ecosystem for its projects, and every source for more dependencies.
    pub fn load(
        root: PathBuf,
        ecosystems: &[&dyn Ecosystem],
        sources: &[Box<dyn DependencySource>],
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
        Self::new(root, projects, sources)
    }

    pub fn new(
        root: PathBuf,
        mut projects: Vec<Project>,
        sources: &[Box<dyn DependencySource>],
    ) -> Result<Self> {
        projects.sort_by_cached_key(|project| (project.path.clone(), project.id()));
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
        let mut dependents = vec![BTreeSet::new(); projects.len()];
        for (index, project) in projects.iter().enumerate() {
            for id in &project.dependencies {
                // Python projects can list themselves, to combine their optional dependencies
                if let Some(dependency) = indexes.get(id)
                    && *dependency != index
                {
                    dependents[*dependency].insert(index);
                }
            }
        }
        for source in sources {
            for Dependency { dependent, dependency } in
                source.find_dependencies(&root, &projects)?
            {
                dependents[indexes[&dependency.id()]].insert(indexes[&dependent.id()]);
            }
        }
        let sorted = sort_by_dependency(&dependents).map_err(|Cycle(indexes)| {
            let ids: Vec<_> =
                indexes.iter().map(|index| projects[*index].id().to_string()).collect();
            anyhow!(
                "{} depends on {}. Projects can't depend on each other in a circle. Move what they share into another project.",
                ids.join(" depends on "),
                ids[0],
            )
        })?;
        Ok(Self { root, projects, dependents, sorted })
    }

    /// Every project, sorted by folder.
    pub fn projects(&self) -> &[Project] {
        &self.projects
    }

    /// The projects that depend on this one directly.
    pub fn dependents_of(&self, project: &Project) -> impl Iterator<Item = &Project> {
        let index = self.projects.iter().position(|other| other == project);
        index
            .into_iter()
            .flat_map(|index| &self.dependents[index])
            .map(|dependent| &self.projects[*dependent])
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

    /// Where a project's folder is on this computer.
    pub fn absolute_path_of(&self, project: &Project) -> PathBuf {
        project.path.to_logical_path(&self.root)
    }

    /// The project that a file belongs to. More than one if they share a folder.
    pub fn owners_of(&self, file: &RelativePath) -> Vec<&Project> {
        let depth = |project: &Project| project.path.normalize().components().count();
        let is_owner = |project: &&Project| file.starts_with(project.path.normalize());
        let owners = || self.projects.iter().filter(is_owner);
        let deepest = owners().map(depth).max();
        owners().filter(|project| Some(depth(project)) == deepest).collect()
    }

    /// Every project after its dependencies.
    pub fn sorted_by_dependency(&self) -> Vec<&Project> {
        self.sorted.iter().map(|index| &self.projects[*index]).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::{DeclaredDependencies, EcosystemId, ProjectId, Version, Visibility};

    fn project(ecosystem: &'static str, name: &str, path: &str, dependencies: &[&str]) -> Project {
        Project {
            ecosystem: ecosystem.into(),
            name: name.into(),
            path: path.into(),
            version: Some("1.0.0".into()),
            visibility: Some(Visibility::Private),
            dependencies: dependencies
                .iter()
                .map(|name| ProjectId::new(ecosystem.into(), (*name).into()))
                .collect(),
        }
    }

    /// The website depends on the Rust package `prices` through `ui`, which only the config knows.
    fn load() -> Workspace {
        let projects = vec![
            project("node", "web", "apps/web", &["ui"]),
            project("cargo", "api", "apps/api", &["prices"]),
            project("node", "ui", "packages/ui", &[]),
            project("cargo", "prices", "packages/prices", &[]),
        ];
        let declared = DeclaredDependencies(BTreeMap::from([("ui".into(), vec!["prices".into()])]));
        Workspace::new("/repo".into(), projects, &[Box::new(declared)]).unwrap()
    }

    fn names<'a>(projects: impl IntoIterator<Item = &'a Project>) -> Vec<&'a str> {
        projects.into_iter().map(|project| project.name.as_str()).collect()
    }

    #[test]
    fn knows_who_depends_on_a_project() {
        let workspace = load();
        let dependents = |name| names(workspace.dependents_of(workspace.get(name).unwrap()));
        assert_eq!(dependents("prices"), ["api", "ui"]);
        assert_eq!(dependents("ui"), ["web"]);
        assert_eq!(dependents("web"), [] as [&str; 0]);
    }

    #[test]
    fn puts_projects_after_their_dependencies() {
        let workspace = load();
        let sorted = names(workspace.sorted_by_dependency());
        let index = |name| sorted.iter().position(|other| *other == name).unwrap();
        assert_eq!(sorted.len(), 4);
        assert!(index("prices") < index("api"), "{sorted:?}");
        assert!(index("prices") < index("ui"), "{sorted:?}");
        assert!(index("ui") < index("web"), "{sorted:?}");
    }

    #[test]
    fn refuses_projects_that_depend_on_each_other_in_a_circle() {
        let projects = vec![
            project("node", "web", "apps/web", &["ui"]),
            project("node", "ui", "packages/ui", &["icons"]),
            project("node", "icons", "packages/icons", &["ui"]),
        ];
        let error = Workspace::new("/repo".into(), projects, &[]).unwrap_err().to_string();
        assert!(
            error.starts_with("node:icons depends on node:ui depends on node:icons."),
            "{error}"
        );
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
        assert_eq!(names(workspace.dependents_of(&workspace.projects()[0])), [] as [&str; 0]);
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
    fn knows_where_a_project_is_on_this_computer() {
        let projects =
            vec![project("node", "site", ".", &[]), project("node", "ui", "packages/ui", &[])];
        let workspace = Workspace::new("/repo".into(), projects, &[]).unwrap();
        let find = |name| workspace.absolute_path_of(workspace.get(name).unwrap());
        assert_eq!(find("site"), Path::new("/repo"));
        assert_eq!(find("ui"), Path::new("/repo/packages/ui"));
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
