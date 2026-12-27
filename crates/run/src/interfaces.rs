use std::path::Path;

use anyhow::Result;

use crate::{Step, TaskList};

/// Where tasks are written down, like in Markdown files.
pub trait TaskSource {
    /// Finds the tasks in these folders, which are relative to the root. `.` is the root itself.
    fn find_tasks(&self, root: &Path, folders: &[&str]) -> Result<Vec<TaskList>>;
}

/// Runs a single step, like in a shell. A cache would be a runner around another one, which only
/// asks that one when it doesn't have the result.
pub trait Runner: Sync {
    /// Returns whether it succeeded. Fails if it couldn't run at all.
    fn run(&self, step: &Step, args: &[String], print: &(dyn Fn(&str) + Sync)) -> Result<bool>;
}
