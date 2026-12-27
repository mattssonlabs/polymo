use std::{collections::BTreeMap, path::Path};

use anyhow::Result;

use crate::{Project, find_project};

/// A project that has another project's code in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Link<'a> {
    pub user: &'a Project,
    pub used: &'a Project,
}

/// Knows links that no manifest has, like a website that uses a Rust package. Links within a
/// language come from its [`crate::Ecosystem`].
pub trait LinkSource {
    fn find_links<'a>(&self, root: &Path, projects: &'a [Project]) -> Result<Vec<Link<'a>>>;
}

/// Links that someone wrote down, from a project to the ones it uses.
pub struct DeclaredLinks(pub BTreeMap<String, Vec<String>>);

impl LinkSource for DeclaredLinks {
    fn find_links<'a>(&self, _root: &Path, projects: &'a [Project]) -> Result<Vec<Link<'a>>> {
        let pairs =
            self.0.iter().flat_map(|(user, uses)| uses.iter().map(move |used| (user, used)));
        pairs
            .map(|(user, used)| {
                Ok(Link {
                    user: find_project(projects, user)?,
                    used: find_project(projects, used)?,
                })
            })
            .collect()
    }
}
