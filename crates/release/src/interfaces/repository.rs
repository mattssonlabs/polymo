use anyhow::Result;
use relative_path::RelativePathBuf;

/// The version control system, like Git.
pub trait Repository {
    /// The files that differ from the point where the current branch left `base`.
    fn changed_files(&self, base: &str) -> Result<Vec<RelativePathBuf>>;

    /// A file's content at the point where the current branch left `base`, if it existed.
    fn read_from(&self, base: &str, file: &str) -> Result<Option<String>>;
}
