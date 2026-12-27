use std::{collections::BTreeMap, path::PathBuf, thread};

use anyhow::{Context, Result, anyhow, bail};
use polymo_dependencies::{Cycle, Dependency, DependencyGraph};
use relative_path::RelativePath;

use crate::{DependencySource, Ecosystem, Project, ProjectId};

/// Finds a project by its name, by `ecosystem:name` when several languages have the same name, or by
/// its folder.
pub fn find_project<'a>(projects: &'a [Project], reference: &str) -> Result<&'a Project> {
    let find = |matches: &dyn Fn(&Project) -> bool| -> Vec<&Project> {
        projects.iter().filter(|project| matches(project)).collect()
    };
    let mut found =
        find(&|project| project.name == reference || project.id().to_string() == reference);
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

#[derive(Debug)]
pub struct Workspace {
    pub root: PathBuf,
    projects: Vec<Project>,
    /// Where each project is in `projects`.
    indexes: BTreeMap<ProjectId, usize>,
    dependency_graph: DependencyGraph<ProjectId>,
}

impl Workspace {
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
                .map(|search| search.join().expect("finding projects shouldn't panic"))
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
        let mut dependencies = vec![];
        for project in &projects {
            for id in &project.dependencies {
                // Python projects can list themselves, to combine their optional dependencies
                if indexes.contains_key(id) && *id != project.id() {
                    dependencies
                        .push(Dependency { dependent: project.id(), dependency: id.clone() });
                }
            }
        }
        for source in sources {
            for Dependency { dependent, dependency } in
                source.find_dependencies(&root, &projects)?
            {
                dependencies
                    .push(Dependency { dependent: dependent.id(), dependency: dependency.id() });
            }
        }
        let dependency_graph = DependencyGraph::new(projects.iter().map(Project::id), dependencies)
            .map_err(explain_cycle)?;
        Ok(Self { root, projects, indexes, dependency_graph })
    }

    /// Sorted by folder.
    pub fn projects(&self) -> &[Project] {
        &self.projects
    }

    /// Only direct ones, but also the ones that no manifest lists.
    pub fn dependencies_of(&self, project: &Project) -> impl Iterator<Item = &Project> {
        self.dependency_graph
            .dependencies_of(&project.id())
            .into_iter()
            .map(|id| self.get_by_id(id))
    }

    /// Only direct ones, but also the ones that no manifest lists.
    pub fn dependents_of(&self, project: &Project) -> impl Iterator<Item = &Project> {
        self.dependency_graph.dependents_of(&project.id()).into_iter().map(|id| self.get_by_id(id))
    }

    fn get_by_id(&self, id: &ProjectId) -> &Project {
        &self.projects[self.indexes[id]]
    }

    pub fn get(&self, reference: &str) -> Result<&Project> {
        find_project(&self.projects, reference)
    }

    /// The shortest name that `get` finds this project by.
    pub fn name_of(&self, project: &Project) -> String {
        let same = self.projects.iter().filter(|other| other.name == project.name);
        if same.count() > 1 { project.id().to_string() } else { project.name.clone() }
    }

    pub fn absolute_path_of(&self, project: &Project) -> PathBuf {
        project.path.to_logical_path(&self.root)
    }

    /// The closest project, or several if they share a folder.
    pub fn owners_of(&self, file: &RelativePath) -> Vec<&Project> {
        let depth = |project: &Project| project.path.normalize().components().count();
        let is_owner = |project: &&Project| file.starts_with(project.path.normalize());
        let owners = || self.projects.iter().filter(is_owner);
        let deepest = owners().map(depth).max();
        owners().filter(|project| Some(depth(project)) == deepest).collect()
    }

    /// Dependencies come first.
    pub fn sorted_by_dependency(&self) -> Vec<&Project> {
        self.dependency_graph.sorted().into_iter().map(|id| self.get_by_id(id)).collect()
    }
}

fn explain_cycle(Cycle(ids): Cycle<ProjectId>) -> anyhow::Error {
    let names: Vec<_> = ids.iter().map(ProjectId::to_string).collect();
    let width = names.iter().map(String::len).max().unwrap_or_default();
    let next_names = names.iter().cycle().skip(1);
    let lines: Vec<_> = names
        .iter()
        .zip(next_names)
        .map(|(name, next)| format!("  {name:width$}  →  {next}"))
        .collect();
    anyhow!(
        "These projects depend on each other in a circle:\n\n{}\n\nRemove one of these dependencies, or move what they share into another project.",
        lines.join("\n"),
    )
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::{DeclaredDependencies, EcosystemId, Version, Visibility};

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
    fn knows_what_a_project_depends_on() {
        let workspace = load();
        let dependencies = |name| names(workspace.dependencies_of(workspace.get(name).unwrap()));
        assert_eq!(dependencies("web"), ["ui"]);
        assert_eq!(dependencies("ui"), ["prices"]);
        assert_eq!(dependencies("prices"), [] as [&str; 0]);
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
        assert_eq!(
            error,
            "\
These projects depend on each other in a circle:

  node:ui     →  node:icons
  node:icons  →  node:ui

Remove one of these dependencies, or move what they share into another project."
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
