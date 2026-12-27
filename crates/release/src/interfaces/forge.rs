use anyhow::Result;

/// The website that hosts the repo, like GitHub.
pub trait Forge {
    /// Creates the pull request for a branch, or updates the one that's open. Returns its URL.
    fn save_pull_request(&self, pull_request: &PullRequest) -> Result<String>;

    fn close_pull_request(&self, branch: &str) -> Result<()>;
}

pub struct PullRequest<'a> {
    pub branch: &'a str,
    /// The branch it goes into.
    pub base: &'a str,
    pub title: &'a str,
    pub body: &'a str,
}
