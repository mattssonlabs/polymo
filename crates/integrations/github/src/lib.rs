use std::env;

use anyhow::{Context, Result, bail};
use polymo_release::interfaces::{Forge, PullRequest};
use polymo_support::http;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use ureq::{Agent, Body, http::Response};

/// GitHub, with the repo and token that GitHub Actions gives.
pub struct GitHub {
    agent: Agent,
    api_url: String,
}

#[derive(Deserialize)]
struct Created {
    html_url: String,
}

#[derive(Deserialize)]
struct Found {
    number: u64,
}

impl Default for GitHub {
    fn default() -> Self {
        let api_url = env::var("GITHUB_API_URL").unwrap_or("https://api.github.com".into());
        Self { agent: http::agent(), api_url }
    }
}

fn repository() -> Result<String> {
    env::var("GITHUB_REPOSITORY").context("Set GITHUB_REPOSITORY to the repo, like `owner/name`.")
}

impl GitHub {
    fn send(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Response<Body>> {
        let token = env::var("GITHUB_TOKEN").or_else(|_| env::var("GH_TOKEN"));
        let token = token.context("Set GITHUB_TOKEN to use GitHub.")?;
        let request = ureq::http::Request::builder()
            .method(method)
            .uri(format!("{}/repos/{}{path}", self.api_url, repository()?))
            .header("accept", "application/vnd.github+json")
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .header("user-agent", "polymo")
            .header("x-github-api-version", "2022-11-28");
        let mut response = match body {
            Some(body) => self.agent.run(request.body(body.to_string())?)?,
            None => self.agent.run(request.body(())?)?,
        };
        let status = response.status().as_u16();
        if status >= 400 && status != 404 {
            let answer = response.body_mut().read_to_string().unwrap_or_default();
            bail!("GitHub answered {status} to {method} {path}: {answer}");
        }
        Ok(response)
    }

    fn request<T: DeserializeOwned>(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<T> {
        let mut response = self.send(method, path, body)?;
        if !response.status().is_success() {
            bail!("GitHub can't find {path}, or the token isn't allowed to see it.");
        }
        Ok(response.body_mut().read_json()?)
    }

    fn find_pull_request(&self, branch: &str) -> Result<Option<u64>> {
        let repository = repository()?;
        let owner = repository.split('/').next().unwrap_or_default();
        let path = format!("/pulls?state=open&head={owner}:{branch}");
        let found: Vec<Found> = self.request("GET", &path, None)?;
        Ok(found.first().map(|found| found.number))
    }
}

impl Forge for GitHub {
    fn save_pull_request(&self, pull_request: &PullRequest) -> Result<String> {
        let PullRequest { branch, base, title, body } = pull_request;
        let saved: Created = match self.find_pull_request(branch)? {
            Some(number) => {
                let changes = json!({ "title": title, "body": body, "base": base });
                self.request("PATCH", &format!("/pulls/{number}"), Some(&changes))?
            }
            None => {
                let new = json!({ "title": title, "body": body, "base": base, "head": branch });
                self.request("POST", "/pulls", Some(&new))?
            }
        };
        Ok(saved.html_url)
    }

    fn close_pull_request(&self, branch: &str) -> Result<()> {
        if let Some(number) = self.find_pull_request(branch)? {
            let changes = json!({ "state": "closed" });
            self.request::<Value>("PATCH", &format!("/pulls/{number}"), Some(&changes))?;
        }
        Ok(())
    }
}
