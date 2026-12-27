use std::env;

use anyhow::{Context, Error, Result};
use octocrab::{
    Octocrab,
    models::pulls,
    params::{State, pulls::State as NewState},
};
use polymo_release::interfaces::{Forge, PullRequest};
use reqwest::{Client, StatusCode};
use tokio::runtime;

/// Finds Polymo's own comment again.
const MARKER: &str = "<!-- polymo-release -->";

/// GitHub, with the repo and token that GitHub Actions gives.
pub struct GitHub;

/// The repo on GitHub, and what's needed to ask about it.
struct Repo {
    api: Octocrab,
    owner: String,
    name: String,
}

impl Repo {
    fn connect() -> Result<Self> {
        let repository = env::var("GITHUB_REPOSITORY").ok();
        let (owner, name) = repository
            .as_deref()
            .and_then(|repository| repository.split_once('/'))
            .context("Set GITHUB_REPOSITORY to the repo, like `owner/name`.")?;
        let token = env::var("GITHUB_TOKEN").or_else(|_| env::var("GH_TOKEN"));
        let mut api =
            Octocrab::builder().personal_token(token.context("Set GITHUB_TOKEN to use GitHub.")?);
        if let Ok(url) = env::var("GITHUB_API_URL") {
            api = api.base_uri(url)?;
        }
        // Unlike the default client, this one goes through a proxy if the system has one
        let api = api.build_with_reqwest(Client::new())?;
        Ok(Self { api, owner: owner.into(), name: name.into() })
    }

    async fn find_pull_request(&self, branch: &str) -> Result<Option<pulls::PullRequest>> {
        let pulls = self.api.pulls(&self.owner, &self.name);
        let head = format!("{}:{branch}", self.owner);
        let found = pulls.list().state(State::Open).head(head).send().await?;
        Ok(found.items.into_iter().next())
    }
}

/// Octocrab is async, and the rest of Polymo isn't. So this waits until the work is done.
fn wait_for<T>(work: impl AsyncFnOnce(Repo) -> Result<T>) -> Result<T> {
    let runtime = runtime::Builder::new_current_thread().enable_all().build()?;
    runtime.block_on(async { work(Repo::connect()?).await }).map_err(|error| {
        if is_not_found(&error) {
            error.context("GitHub can't find it, or the token isn't allowed to see it.")
        } else {
            error
        }
    })
}

fn is_not_found(error: &Error) -> bool {
    matches!(
        error.downcast_ref(),
        Some(octocrab::Error::GitHub { source, .. }) if source.status_code == StatusCode::NOT_FOUND
    )
}

impl Forge for GitHub {
    fn save_pull_request(&self, pull_request: &PullRequest) -> Result<String> {
        let PullRequest { branch, base, title, body } = *pull_request;
        wait_for(async |repo| {
            let pulls = repo.api.pulls(&repo.owner, &repo.name);
            let saved = match repo.find_pull_request(branch).await? {
                Some(found) => {
                    pulls.update(found.number).title(title).body(body).base(base).send().await?
                }
                None => pulls.create(title, branch, base).body(body).send().await?,
            };
            Ok(saved.html_url.context("GitHub didn't say where the pull request is.")?.into())
        })
    }

    fn close_pull_request(&self, branch: &str) -> Result<()> {
        wait_for(async |repo| {
            if let Some(found) = repo.find_pull_request(branch).await? {
                let pulls = repo.api.pulls(&repo.owner, &repo.name);
                pulls.update(found.number).state(NewState::Closed).send().await?;
            }
            Ok(())
        })
    }

    fn save_comment(&self, pull_request: u64, text: &str) -> Result<()> {
        wait_for(async |repo| {
            let issues = repo.api.issues(&repo.owner, &repo.name);
            let text = format!("{MARKER}\n{text}");
            let first = issues.list_comments(pull_request).per_page(100).send().await?;
            let comments = repo.api.all_pages(first).await?;
            let own = comments
                .iter()
                .find(|comment| comment.body.as_ref().is_some_and(|body| body.starts_with(MARKER)));
            match own {
                Some(own) => issues.update_comment(own.id, text).await?,
                None => issues.create_comment(pull_request, text).await?,
            };
            Ok(())
        })
    }

    fn has_release(&self, tag: &str) -> Result<bool> {
        wait_for(async |repo| {
            let repos = repo.api.repos(&repo.owner, &repo.name);
            let tag = tag.replace('@', "%40").replace('/', "%2F");
            match repos.releases().get_by_tag(&tag).await.map_err(Error::from) {
                Ok(_) => Ok(true),
                Err(error) if is_not_found(&error) => {
                    // GitHub gives the same answer when the token isn't allowed to see the repo
                    repos.get().await?;
                    Ok(false)
                }
                Err(error) => Err(error),
            }
        })
    }

    fn create_release(&self, tag: &str, notes: &str) -> Result<()> {
        wait_for(async |repo| {
            let repos = repo.api.repos(&repo.owner, &repo.name);
            repos.releases().create(tag).name(tag).body(notes).send().await?;
            Ok(())
        })
    }
}
