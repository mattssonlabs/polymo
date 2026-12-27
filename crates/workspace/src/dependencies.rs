use std::{collections::BTreeMap, path::Path};

use anyhow::Result;

use crate::{Project, find_project};

/// One project that depends on another, so it has the other one's code in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dependency<'a> {
    pub dependent: &'a Project,
    pub dependency: &'a Project,
}

/// Knows dependencies that no manifest has, like a website that depends on a Rust package. The ones
/// within a language come from its [`crate::Ecosystem`].
pub trait DependencySource {
    fn find_dependencies<'a>(
        &self,
        root: &Path,
        projects: &'a [Project],
    ) -> Result<Vec<Dependency<'a>>>;
}

/// Dependencies that someone wrote down, by the project that has them.
pub struct DeclaredDependencies(pub BTreeMap<String, Vec<String>>);

impl DependencySource for DeclaredDependencies {
    fn find_dependencies<'a>(
        &self,
        _root: &Path,
        projects: &'a [Project],
    ) -> Result<Vec<Dependency<'a>>> {
        let mut found = vec![];
        for (dependent, dependencies) in &self.0 {
            for dependency in dependencies {
                found.push(Dependency {
                    dependent: find_project(projects, dependent)?,
                    dependency: find_project(projects, dependency)?,
                });
            }
        }
        Ok(found)
    }
}
