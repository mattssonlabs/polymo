//! Publishing to stand-ins for npm and crates.io, also when it goes wrong halfway.

mod support;

use support::{
    Repo,
    server::{Failure, Server},
};

/// A repo with a committed release of a library in every language.
fn prepare() -> (Repo, Server) {
    let (mut repo, server) = (Repo::new(), Server::start());
    let url = &server.url;
    let address = url.strip_prefix("http://").unwrap();

    repo.replace(
        "packages/ms/package.json",
        "\"access\": \"public\"",
        &format!("\"access\": \"public\", \"registry\": \"{url}/npm/\""),
    );
    repo.write(".npmrc", &format!("//{address}/npm/:_authToken=test\n"));
    repo.replace("packages/itoa/Cargo.toml", "publish = true", "publish = [\"fake\"]");
    repo.write(
        ".cargo/config.toml",
        &format!("[registries.fake]\nindex = \"sparse+{url}/cargo/\"\n"),
    );
    repo.set_env("CARGO_REGISTRIES_FAKE_TOKEN", "test");
    // Cargo would ask to switch to HTTP/2, which the stand-in does not understand
    repo.set_env("CARGO_HTTP_MULTIPLEXING", "false");
    repo.note("one", "ms: minor\nitoa: minor\ngreeting: minor", "Better");
    repo.commit();
    repo.polymo_passes("release version");
    repo.commit();
    (repo, server)
}

#[track_caller]
fn expect_everything(repo: &Repo, server: &Server) {
    let mut uploads = server.uploads();
    uploads.sort();
    assert_eq!(uploads, ["cargo itoa 1.1.0", "npm ms 2.2.0"]);
    let expected = [
        "apps/worker/v1.0.0",
        "apps/worker/v1.0.1",
        "cargo/itoa@1.1.0",
        "node/ms@2.2.0",
        "packages/greeting/v1.0.0",
        "packages/greeting/v1.1.0",
    ];
    assert_eq!(repo.tags(), expected);
}

#[test]
fn publishes_every_language_once() {
    let (repo, server) = prepare();
    let output = repo.polymo_passes("release status --json");
    assert!(output.contains("\"isRelease\":true"), "{output}");

    let output = repo.polymo_passes("release publish --dry-run");
    assert!(output.contains("node/ms@2.2.0 on npm: missing"), "{output}");
    assert_eq!(server.uploads(), [] as [std::string::String; 0]);
    assert_eq!(repo.tags().len(), 2);

    repo.polymo_passes("release publish");
    expect_everything(&repo, &server);
    assert_eq!(repo.polymo_passes("release publish"), "");
    expect_everything(&repo, &server);
}

#[test]
fn continues_a_release_that_failed_halfway() {
    let (repo, server) = prepare();
    server.fail_next("cargo itoa", Failure::Refused);
    let output = repo.polymo_fails("release publish", "cargo/itoa@1.1.0 on crates.io: failed");
    assert!(output.contains("cargo/itoa@1.1.0 on git tag: skipped"), "{output}");
    // What has nothing to do with the failures goes on
    assert!(output.contains("node/ms@2.2.0 on npm: published"), "{output}");
    assert!(output.contains("packages/greeting/v1.1.0 on git tag: published"), "{output}");

    let output = repo.polymo_passes("release publish");
    assert!(!output.contains("node/ms@2.2.0"), "{output}");
    expect_everything(&repo, &server);
}

#[test]
fn notices_that_a_version_arrived_when_the_answer_is_lost() {
    let (repo, server) = prepare();
    server.fail_next("npm ms", Failure::AnswerLost);
    server.fail_next("cargo itoa", Failure::AnswerLost);
    repo.polymo_passes("release publish");
    expect_everything(&repo, &server);
}

#[test]
fn only_publishes_the_commit_of_the_release() {
    let (repo, server) = prepare();
    repo.write("packages/ms/index.ts", "export const ms = 2;");
    repo.polymo_fails("release publish", "There are uncommitted changes.");
    repo.commit();
    repo.polymo_fails("release publish", "The latest release is commit");
    assert_eq!(server.uploads(), [] as [std::string::String; 0]);
}

#[test]
fn stops_when_a_registry_cannot_be_reached() {
    let (repo, server) = prepare();
    repo.replace(".cargo/config.toml", &server.url, "http://127.0.0.1:1");
    repo.write(
        ".polymo/releases.json",
        &repo.read(".polymo/releases.json").replace("\n}", "\n}\n"),
    );
    repo.commit();
    repo.polymo_fails("release publish", "cargo/itoa@1.1.0 on crates.io: failed");
    assert!(!repo.tags().contains(&"cargo/itoa@1.1.0".into()));
}

#[test]
fn a_tag_that_is_refused_holds_back_its_dependents() {
    let repo = Repo::new();
    repo.note("one", "prices: patch", "Fixed");
    repo.commit();
    repo.polymo_passes("release version");
    repo.commit();

    // The server refuses one tag
    let hook = "../server.git/hooks/update";
    repo.write(hook, "#!/bin/sh\ncase \"$1\" in refs/tags/cargo/prices*) exit 1;; esac\n");
    repo.pass("chmod", &["+x", hook]);
    let output = repo.polymo_fails("release publish", "cargo/prices@1.0.1 on git tag: failed");
    let skipped =
        "cargo/api@1.0.1 on git tag: skipped, because cargo/prices@1.0.1 failed on git tag";
    assert!(output.contains(skipped), "{output}");

    repo.write(hook, "#!/bin/sh\n");
    let output = repo.polymo_passes("release publish");
    assert!(output.contains("cargo/prices@1.0.1 on git tag: published"), "{output}");
    assert!(output.contains("cargo/api@1.0.1 on git tag: published"), "{output}");
}
