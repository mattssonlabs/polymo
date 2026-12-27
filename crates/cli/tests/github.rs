//! What GitHub is asked to do.

mod support;

use support::{Repo, server::Server};

fn prepare() -> (Repo, Server) {
    let (mut repo, server) = (Repo::new(), Server::start());
    repo.set_env("GITHUB_API_URL", &server.url);
    repo.set_env("GITHUB_REPOSITORY", "example/demo");
    repo.set_env("GITHUB_TOKEN", "test");
    (repo, server)
}

#[test]
fn keeps_one_pull_request_up_to_date() {
    let (repo, server) = prepare();
    let output = repo.polymo_passes("release pull-request");
    assert_eq!(output, "Nothing is waiting for a release.\n");

    repo.note("one", "greeting: minor", "A warmer greeting");
    repo.commit();
    assert_eq!(repo.polymo_passes("release pull-request"), "https://github.example/pull/7\n");
    // The local branch and files stay as they were
    assert_eq!(repo.git("branch --show-current"), "main\n");
    assert!(repo.read(".changeset/one.md").contains("A warmer greeting"));
    assert!(!repo.root().join("packages/greeting/CHANGELOG.md").exists());
    let changelog = repo.git("show polymo/release:packages/greeting/CHANGELOG.md");
    assert!(changelog.contains("## 1.1.0"), "{changelog}");

    repo.note("two", "ms: patch", "Fixed");
    repo.commit();
    repo.polymo_passes("release pull-request");
    let changes = server.changes();
    assert_eq!(changes.len(), 2);
    let (change, body) = &changes[1];
    assert_eq!(change, "PATCH pulls/7");
    let text = body["body"].as_str().unwrap();
    assert!(
        text.contains("### `go:greeting` 1.1.0\n\n#### Minor Changes\n\n- A warmer greeting\n")
    );
    assert!(text.contains("### `node:ms` 2.1.4"), "{text}");
}

#[test]
fn an_old_commit_leaves_the_pull_request_alone() {
    let (repo, server) = prepare();
    repo.note("one", "prices: minor", "Prices in SEK");
    repo.commit();
    repo.git("push -q origin main");
    repo.git("switch -q --detach HEAD^");
    let output = repo.polymo_passes("release pull-request");
    assert!(output.starts_with("The main branch has newer commits"), "{output}");
    assert_eq!(server.changes().len(), 0);
}

#[test]
fn keeps_one_comment_up_to_date() {
    let (repo, server) = prepare();
    repo.git("switch -q -c feature");
    repo.note("one", "ms: patch", "Fixed");
    repo.polymo_passes("release preview --comment 7");
    repo.note("one", "ms: patch", "Fixed it");
    repo.polymo_passes("release preview --comment 7");
    let changes = server.changes();
    assert_eq!(changes[0].0, "POST issues/7/comments");
    assert_eq!(changes[1].0, "POST issues/comments/3");
    assert!(changes[1].1["body"].as_str().unwrap().contains("- Fixed it"));
}

#[test]
fn creates_a_release_page_once() {
    let (repo, server) = prepare();
    repo.write("polymo.toml", "release.targets = [\"git-tag\", \"github-release\"]\n");
    repo.note("one", "greeting: minor", "A warmer greeting");
    repo.commit();
    repo.polymo_passes("release version");
    repo.commit();
    repo.polymo_passes("release publish");
    repo.polymo_passes("release publish");
    let changes = server.changes();
    assert_eq!(changes.len(), 2);
    assert_eq!(changes[0].1["tag_name"], "packages/greeting/v1.1.0");
    assert_eq!(changes[0].1["body"], "### Minor Changes\n\n- A warmer greeting");
    assert_eq!(changes[1].1["tag_name"], "apps/worker/v1.0.1");
}

#[test]
fn stops_when_the_token_is_not_allowed_to_see_the_repo() {
    let (mut repo, server) = prepare();
    repo.set_env("GITHUB_REPOSITORY", "example/hidden");
    repo.write("polymo.toml", "release.targets = [\"git-tag\", \"github-release\"]\n");
    repo.note("one", "greeting: minor", "A warmer greeting");
    repo.commit();
    repo.polymo_passes("release version");
    repo.commit();
    repo.polymo_fails("release publish", "the token isn't allowed to see it");
    assert_eq!(server.changes(), []);
}
