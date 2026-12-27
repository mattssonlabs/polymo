use std::path::PathBuf;

use anyhow::Result;
use polymo_release::interfaces::Repository;
use polymo_support::Run;
use relative_path::RelativePathBuf;

pub struct Git {
    pub root: PathBuf,
}

impl Git {
    fn run(&self, args: &[&str]) -> Result<String> {
        Ok(Run::new("git", &self.root).args(args).output()?.trim().into())
    }

    /// For commands with `-z`, which separates files so that their names can have any character.
    fn list(&self, args: &[&str]) -> Result<Vec<String>> {
        let output = Run::new("git", &self.root).args(args).output()?;
        Ok(output.split('\0').filter(|file| !file.is_empty()).map(Into::into).collect())
    }
}

impl Repository for Git {
    fn changed_files(&self, base: &str) -> Result<Vec<RelativePathBuf>> {
        let mut files =
            self.list(&["diff", "--merge-base", base, "--name-only", "--no-renames", "-z"])?;
        files.extend(self.list(&["ls-files", "--others", "--exclude-standard", "-z"])?);
        Ok(files.into_iter().map(Into::into).collect())
    }

    fn read_from(&self, base: &str, file: &str) -> Result<Option<String>> {
        let start = self.run(&["merge-base", base, "HEAD"])?;
        if self.list(&["ls-tree", "-z", "--name-only", &start, "--", file])?.is_empty() {
            return Ok(None);
        }
        let content = Run::new("git", &self.root).args(["show", &format!("{start}:{file}")]);
        Ok(Some(content.output()?))
    }
}
