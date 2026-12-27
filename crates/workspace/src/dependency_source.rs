use std::{collections::BTreeMap, path::Path};

use anyhow::Result;
use polymo_dependencies::Dependency;

use crate::{Project, find_project};

/// Knows dependencies that no manifest has, like a website that depends on a Rust package.
pub trait DependencySource {
    fn find_dependencies<'a>(
        &self,
        root: &Path,
        projects: &'a [Project],
    ) -> Result<Vec<Dependency<&'a Project>>>;
}

/// What each project depends on, by name.
pub struct DeclaredDependencies(pub BTreeMap<String, Vec<String>>);

impl DependencySource for DeclaredDependencies {
    fn find_dependencies<'a>(
        &self,
        _root: &Path,
        projects: &'a [Project],
    ) -> Result<Vec<Dependency<&'a Project>>> {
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
