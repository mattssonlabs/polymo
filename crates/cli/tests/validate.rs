//! What pull requests have to follow.

mod support;

use support::Repo;

#[test]
fn a_changed_project_needs_a_note() {
    let repo = Repo::new();
    repo.git("switch -q -c feature");
    repo.write("apps/api/src/main.test.rs", "");
    repo.commit();
    repo.polymo_passes("release validate");

    repo.write("apps/api/src/main.rs", "fn main() {}\n");
    repo.write("packages/itoa/src/lib.rs", "pub fn b() {}\n");
    repo.commit();
    let output = repo.polymo_fails("release validate", "cargo:api changed, but no note");
    assert!(output.contains("cargo:itoa changed, but no note"), "{output}");

    // `none` is an answer too, for changes that don't need a release
    repo.polymo_passes("release add api=none");
    repo.polymo_fails("release validate", "cargo:itoa changed, but no note");
    repo.polymo_passes("release add itoa=patch -m Faster");
    repo.polymo_passes("release validate");

    // The pull request that releases everything has no notes left
    repo.commit();
    repo.git("push -q origin HEAD:main");
    repo.git("switch -q -C main");
    repo.git("switch -q -c release");
    repo.polymo_passes("release version");
    repo.commit();
    repo.polymo_passes("release validate");
}

#[test]
fn a_note_lists_the_dependents_of_a_package() {
    let repo = Repo::new();
    repo.git("switch -q -c feature");
    repo.note("one", "prices: minor", "Prices in SEK");
    repo.polymo_fails("release validate", "one.md doesn't list cargo:api");
    repo.note("one", "prices: minor\napi: none", "Prices in SEK");
    repo.polymo_passes("release validate");

    // Nothing is released here, so there's nobody to tell
    repo.note("two", "prices: none", "Refactored");
    repo.polymo_passes("release validate");

    let preview = repo.polymo_passes("release preview");
    assert!(preview.contains("No user-facing changes in `cargo:api`. Is that right?"));
    let section = "### `cargo:prices` (minor)\n\n#### Minor Changes\n\n- Prices in SEK\n";
    assert!(preview.contains(section), "{preview}");
}

#[test]
fn an_app_can_be_kept_from_depending_on_the_code_of_a_library() {
    let repo = Repo::new();
    repo.write("polymo.toml", "release.rules = [\"published-code-is-installed\"]\n");
    repo.replace("apps/api/Cargo.toml", "\"1.0\"", "{ path = \"../../packages/itoa\" }");
    repo.polymo_fails(
        "release validate",
        "cargo:api depends on the code of cargo:itoa in this repo.",
    );
}

#[test]
fn a_project_has_to_say_if_it_is_public() {
    let repo = Repo::new();
    repo.replace("packages/itoa/Cargo.toml", "publish = true\n", "");
    repo.note("one", "itoa: patch", "");
    let output =
        repo.polymo_fails("release validate", "cargo:itoa doesn't say if it's public or private.");
    assert_eq!(output.lines().count(), 1, "{output}");
    // It can't be released either, so nothing is uploaded by accident
    repo.polymo_fails("release version", "Set `publish` to true or false in its Cargo.toml.");

    repo.replace("packages/itoa/Cargo.toml", "license", "publish = false\nlicense");
    repo.polymo_passes("release validate");
}

#[test]
fn a_preview_says_which_notes_are_wrong() {
    let repo = Repo::new();
    repo.note("one", "cargo:prices: huge", "Prices in SEK");
    repo.commit();
    let preview = repo.polymo_passes("release preview");
    assert!(preview.starts_with("**Fix this to see the release notes:**\n\n- .changeset/one.md: "));
}
