//! Publishing to Git tags, also when it goes wrong halfway.

mod support;

use support::Repo;

/// A repo with a committed release of a library and an internal package.
fn prepare() -> Repo {
    let repo = Repo::new();
    repo.note("one", "itoa: minor\nprices: minor", "Better");
    repo.commit();
    repo.polymo_passes("release version");
    repo.commit();
    repo
}

#[test]
fn publishes_everything_once() {
    let repo = prepare();
    let output = repo.polymo_passes("release status --json");
    assert!(output.contains("\"isRelease\":true"), "{output}");

    let output = repo.polymo_passes("release publish --dry-run");
    assert!(output.contains("cargo/itoa@1.1.0 on git tag: missing"), "{output}");
    assert_eq!(repo.tags().len(), 0);

    repo.polymo_passes("release publish");
    assert_eq!(repo.tags(), ["cargo/api@1.0.1", "cargo/itoa@1.1.0", "cargo/prices@1.1.0"]);
    assert_eq!(repo.polymo_passes("release publish"), "");
}

#[test]
fn only_publishes_the_commit_of_the_release() {
    let repo = prepare();
    repo.write("packages/itoa/src/lib.rs", "pub fn b() {}");
    repo.polymo_fails("release publish", "There are uncommitted changes.");
    repo.commit();
    repo.polymo_fails("release publish", "The latest release is commit");
    assert_eq!(repo.tags().len(), 0);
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
