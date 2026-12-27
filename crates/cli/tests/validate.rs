//! What pull requests have to follow.

mod support;

use support::Repo;

#[test]
fn a_changed_project_needs_a_note() {
    let repo = Repo::new();
    repo.git("switch -q -c feature");
    repo.write("apps/web/index.test.ts", "");
    repo.commit();
    repo.polymo_passes("release validate");

    repo.write("apps/web/index.ts", "export const a = 2;");
    repo.write("apps/worker/main.go", "package main\n\nfunc main() {}\n");
    repo.commit();
    let output = repo.polymo_fails("release validate", "node:@workspace/web changed, but no note");
    assert!(output.contains("go:worker changed, but no note"), "{output}");

    // `none` is an answer too, for changes that don't need a release
    repo.polymo_passes("release add @workspace/web=none");
    repo.polymo_fails("release validate", "go:worker changed, but no note");
    repo.polymo_passes("release add worker=patch -m Faster");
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
    repo.note("one", "\"@workspace/ui\": minor\n\"@workspace/web\": minor", "Faster date picker");
    repo.polymo_fails("release validate", "one.md doesn't list node:@workspace/admin");
    let changes = "\"@workspace/ui\": minor\n\"@workspace/web\": minor\n\"@workspace/admin\": none";
    repo.note("one", changes, "Faster date picker");
    repo.polymo_passes("release validate");

    // Nothing is released here, so there's nobody to tell
    repo.note("two", "\"@workspace/ui\": none", "Refactored");
    repo.polymo_passes("release validate");

    let preview = repo.polymo_passes("release preview");
    assert!(preview.contains("No user-facing changes in `node:@workspace/admin`. Is that right?"));
    let section =
        "### `node:@workspace/web` (minor)\n\n#### Minor Changes\n\n- Faster date picker\n";
    assert!(preview.contains(section), "{preview}");
}

#[test]
fn an_app_can_be_kept_from_depending_on_the_code_of_a_library() {
    let repo = Repo::new();
    repo.write("polymo.toml", "release.rules = [\"published-code-is-installed\"]\n");
    repo.replace("apps/web/package.json", "\"ms\": \"^2.1.3\"", "\"ms\": \"workspace:*\"");
    repo.polymo_fails(
        "release validate",
        "node:@workspace/web depends on the code of node:ms in this repo.",
    );
}

#[test]
fn a_project_has_to_say_if_it_is_public() {
    let repo = Repo::new();
    repo.replace("packages/itoa/Cargo.toml", "publish = true\n", "");
    repo.replace("packages/ui/package.json", ", \"private\": true", "");
    repo.replace("packages/pydates/pyproject.toml", "visibility = \"public\"\n", "");
    repo.note("one", "itoa: patch\n\"@workspace/ui\": patch\npydates: patch", "");

    let output =
        repo.polymo_fails("release validate", "cargo:itoa doesn't say if it's public or private.");
    assert!(
        output.contains("node:@workspace/ui doesn't say if it's public or private."),
        "{output}"
    );
    assert!(output.contains("python:pydates doesn't say if it's public or private."), "{output}");
    assert_eq!(output.lines().count(), 3, "{output}");
    // It can't be released either, so nothing is uploaded by accident
    repo.polymo_fails("release version", "Set `publish` to true or false in its Cargo.toml.");

    repo.replace("packages/itoa/Cargo.toml", "license", "publish = false\nlicense");
    repo.replace("packages/ui/package.json", "\"1.0.0\"", "\"1.0.0\", \"private\": false");
    let classifiers = "classifiers = [\"Private :: Do Not Upload\"]\nrequires-python";
    repo.replace("packages/pydates/pyproject.toml", "requires-python", classifiers);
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
