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

    repo.note("one", "prices: minor", "Prices in SEK");
    repo.commit();
    assert_eq!(repo.polymo_passes("release pull-request"), "https://github.example/pull/7\n");
    // The local branch and files stay as they were
    assert_eq!(repo.git("branch --show-current"), "main\n");
    assert!(repo.read(".changeset/one.md").contains("Prices in SEK"));
    assert!(!repo.root().join("packages/prices/CHANGELOG.md").exists());
    let changelog = repo.git("show polymo/release:packages/prices/CHANGELOG.md");
    assert!(changelog.contains("## 1.1.0"), "{changelog}");

    repo.note("two", "itoa: patch", "Fixed");
    repo.commit();
    repo.polymo_passes("release pull-request");
    let changes = server.changes();
    assert_eq!(changes.len(), 2);
    let (change, body) = &changes[1];
    assert_eq!(change, "PATCH pulls/7");
    let text = body["body"].as_str().unwrap();
    assert!(text.contains("### `cargo:prices` 1.1.0\n\n#### Minor Changes\n\n- Prices in SEK\n"));
    assert!(text.contains("### `cargo:itoa` 1.0.1"), "{text}");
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
