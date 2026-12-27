use std::path::PathBuf;

use anyhow::{Result, bail};
use polymo_release::interfaces::Repository;
use polymo_support::{CommandError, Run};
use relative_path::RelativePathBuf;

/// What `git ls-remote --exit-code` answers, unlike when it can't reach the server.
const NO_MATCHING_REFS: i32 = 2;

pub struct Git {
    pub root: PathBuf,
    pub remote: String,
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

    fn has_uncommitted_changes(&self) -> Result<bool> {
        Ok(!self.run(&["status", "--porcelain"])?.is_empty())
    }

    fn current_commit(&self) -> Result<String> {
        self.run(&["rev-parse", "HEAD"])
    }

    fn last_commit_of(&self, file: &str) -> Result<Option<String>> {
        // Without its first parent, a merge would point to a commit on the merged branch
        let commit = self.run(&["log", "-1", "--first-parent", "-m", "--format=%H", "--", file])?;
        Ok((!commit.is_empty()).then_some(commit))
    }

    fn is_behind(&self, branch: &str) -> Result<bool> {
        let refs = self.run(&["ls-remote", &self.remote, &format!("refs/heads/{branch}")])?;
        let Some(latest) = refs.split_whitespace().next() else {
            return Ok(false);
        };
        // Also fails when the commit isn't here at all, and then it's newer
        Ok(self.run(&["merge-base", "--is-ancestor", latest, "HEAD"]).is_err())
    }

    fn has_ref(&self, name: &str) -> Result<bool> {
        match self.run(&["ls-remote", "--exit-code", &self.remote, name]) {
            Ok(_) => Ok(true),
            Err(error) => match error.downcast_ref::<CommandError>() {
                Some(failed) if failed.code == Some(NO_MATCHING_REFS) => Ok(false),
                _ => Err(error),
            },
        }
    }

    fn push_ref(&self, name: &str, commit: &str) -> Result<()> {
        self.run(&["push", &self.remote, &format!("{commit}:{name}")])?;
        Ok(())
    }

    fn push_branch(
        &self,
        branch: &str,
        message: &str,
        change: &mut dyn FnMut() -> Result<()>,
    ) -> Result<()> {
        if self.has_uncommitted_changes()? {
            bail!("There are uncommitted changes. Commit or remove them first.");
        }
        let start = self.current_commit()?;
        let current = self.run(&["symbolic-ref", "--quiet", "--short", "HEAD"]).ok();
        self.run(&["switch", "--force-create", branch])?;
        let result = change().and_then(|()| {
            self.run(&["add", "--all"])?;
            self.run(&["commit", "--message", message])?;
            self.run(&["push", "--force", &self.remote, &format!("HEAD:refs/heads/{branch}")])
        });
        // Also removes new files that a failure left behind
        self.run(&["add", "--all"])?;
        self.run(&["reset", "--hard"])?;
        match &current {
            Some(current) => self.run(&["switch", current])?,
            None => self.run(&["switch", "--detach", &start])?,
        };
        result.map(drop)
    }
}
