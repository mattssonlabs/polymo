/// Something to run in a project, like its tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub name: String,
    /// The first paragraph about it.
    pub description: String,
    pub requires: Vec<Requirement>,
    /// `None` for a task that only requires others.
    pub script: Option<String>,
    /// Where someone wrote it, like `docs/rust.md:12`.
    pub written_in: String,
}

/// A task that has to succeed first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requirement {
    pub task: String,
    pub whose: Whose,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Whose {
    /// `build`
    Own,
    /// `build in used projects`
    UsedProjects,
    /// `build in prices`
    Project(String),
}

/// Tasks that were written down together.
#[derive(Debug)]
pub struct TaskList {
    pub scope: Scope,
    pub tasks: Vec<Task>,
}

/// Who a list of tasks is for.
#[derive(Debug)]
pub enum Scope {
    /// Only this folder.
    Folder(String),
    /// Every project that matches one of these: a language, or a folder like `apps/*`.
    Projects(Vec<String>),
}
