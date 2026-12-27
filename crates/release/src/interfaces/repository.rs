use anyhow::Result;

/// The version control system, like Git.
pub trait Repository {
    /// The files that differ from the point where the current branch left `base`.
    fn changed_files(&self, base: &str) -> Result<Vec<String>>;

    /// A file's content at the point where the current branch left `base`, if it existed.
    fn read_from(&self, base: &str, file: &str) -> Result<Option<String>>;

    fn has_uncommitted_changes(&self) -> Result<bool>;

    fn current_commit(&self) -> Result<String>;

    /// The latest commit on the current branch that changed a file.
    fn last_commit_of(&self, file: &str) -> Result<Option<String>>;

    /// Asks the server, because a local copy can be missing refs.
    fn has_ref(&self, name: &str) -> Result<bool>;

    fn push_ref(&self, name: &str, commit: &str) -> Result<()>;

    /// Runs `change` on a branch that starts from the current commit, and replaces that branch on
    /// the server.
    fn push_branch(
        &self,
        branch: &str,
        message: &str,
        change: &mut dyn FnMut() -> Result<()>,
    ) -> Result<()>;
}
