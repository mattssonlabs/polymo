//! What pull requests have to follow.

mod support;

use support::Repo;

#[test]
fn a_changed_project_needs_a_note() {
    let repo = Repo::new();
    repo.git("switch -q -c feature");
    repo.write("apps/api/src/main.test.rs", "");
    repo.commit();
    repo.polymo_passes("release check");

    repo.write("apps/api/src/main.rs", "fn main() {}\n");
    repo.write("packages/itoa/src/lib.rs", "pub fn b() {}\n");
    repo.commit();
    let output = repo.polymo_fails("release check", "api changed, but no note");
    assert!(output.contains("itoa changed, but no note"), "{output}");

    repo.note("one", "api: none\nitoa: patch", "");
    repo.polymo_fails("release check", "api changed, but no note");
    repo.note("one", "api: patch\nitoa: patch", "");
    repo.polymo_passes("release check");

    // The pull request that releases everything has no notes left
    repo.commit();
    repo.git("push -q origin HEAD:main");
    repo.git("switch -q -C main");
    repo.git("switch -q -c release");
    repo.polymo_passes("release version");
    repo.commit();
    repo.polymo_passes("release check");
}

#[test]
fn a_note_lists_the_projects_that_use_a_package() {
    let repo = Repo::new();
    repo.git("switch -q -c feature");
    repo.note("one", "prices: minor", "Prices in SEK");
    repo.polymo_fails("release check", "one.md doesn't list api");
    repo.note("one", "prices: minor\napi: none", "Prices in SEK");
    repo.polymo_passes("release check");

    let preview = repo.polymo_passes("release preview");
    assert!(preview.contains("No user-facing changes in `api`. Is that right?"));
    let section = "### `prices` (minor)\n\n#### Minor Changes\n\n- Prices in SEK\n";
    assert!(preview.contains(section), "{preview}");
}

#[test]
fn a_dependency_update_needs_a_note() {
    let repo = Repo::new();
    repo.git("switch -q -c feature");
    // Only the lockfile changes, like with `cargo update`
    repo.replace("Cargo.lock", "1.0.19", "1.0.18");
    repo.commit();
    let output = repo.polymo_fails("release check", "api gets itoa 1.0.18, but no note");
    assert_eq!(output.lines().count(), 1, "{output}");
    repo.note("one", "api: patch", "");
    repo.polymo_passes("release check");
}

#[test]
fn an_app_can_be_kept_from_using_the_code_of_a_library() {
    let repo = Repo::new();
    repo.write("polymo.toml", "release.rules = [\"published-code-is-installed\"]\n");
    repo.replace("apps/api/Cargo.toml", "\"1.0\"", "{ path = \"../../packages/itoa\" }");
    repo.polymo_fails("release check", "api uses the code of itoa in this repo.");
}

#[test]
fn a_project_has_to_say_if_it_is_published() {
    let repo = Repo::new();
    repo.replace("packages/itoa/Cargo.toml", "publish = true\n", "");
    repo.note("one", "itoa: patch", "");
    let output = repo.polymo_fails("release check", "itoa doesn't say if it's published.");
    assert_eq!(output.lines().count(), 1, "{output}");
    // It can't be released either, so nothing is uploaded by accident
    repo.polymo_fails("release version", "Set `publish` to true or false in its Cargo.toml.");

    repo.replace("packages/itoa/Cargo.toml", "license", "publish = false\nlicense");
    repo.polymo_passes("release check");
}
