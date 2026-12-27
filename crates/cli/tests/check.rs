//! What pull requests have to follow.

mod support;

use support::Repo;

#[test]
fn a_changed_project_needs_a_note() {
    let repo = Repo::new();
    repo.git("switch -q -c feature");
    repo.write("apps/web/index.test.ts", "");
    repo.commit();
    repo.polymo_passes("release check");

    repo.write("apps/web/index.ts", "export const a = 2;");
    repo.write("apps/worker/main.go", "package main\n\nfunc main() {}\n");
    repo.commit();
    let output = repo.polymo_fails("release check", "@workspace/web changed, but no note");
    assert!(output.contains("worker changed, but no note"), "{output}");

    repo.note("one", "\"@workspace/web\": none\nworker: patch", "");
    repo.polymo_fails("release check", "@workspace/web changed, but no note");
    repo.note("one", "\"@workspace/web\": patch\nworker: patch", "");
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
    repo.note("one", "\"@workspace/ui\": minor\n\"@workspace/web\": minor", "Faster date picker");
    repo.polymo_fails("release check", "one.md doesn't list @workspace/admin");
    let changes = "\"@workspace/ui\": minor\n\"@workspace/web\": minor\n\"@workspace/admin\": none";
    repo.note("one", changes, "Faster date picker");
    repo.polymo_passes("release check");

    let preview = repo.polymo_passes("release preview");
    assert!(preview.contains("No user-facing changes in `@workspace/admin`. Is that right?"));
    let section = "### `@workspace/web` (minor)\n\n#### Minor Changes\n\n- Faster date picker\n";
    assert!(preview.contains(section), "{preview}");
}

#[test]
fn a_dependency_update_needs_a_note() {
    let repo = Repo::new();
    repo.git("switch -q -c feature");
    // Only the lockfiles change, like with `cargo update`
    repo.replace("Cargo.lock", "1.0.19", "1.0.18");
    repo.replace("pnpm-lock.yaml", "ms@2.1.3", "ms@2.1.4");
    repo.replace("pnpm-lock.yaml", "version: 2.1.3", "version: 2.1.4");
    repo.commit();
    let output = repo.polymo_fails("release check", "api gets itoa 1.0.18, but no note");
    assert!(output.contains("@workspace/web gets ms@2.1.4, but no note"), "{output}");
    assert_eq!(output.lines().count(), 2, "{output}");
    repo.note("one", "api: patch\n\"@workspace/web\": patch", "");
    repo.polymo_passes("release check");
}

#[test]
fn an_app_can_be_kept_from_using_the_code_of_a_library() {
    let repo = Repo::new();
    repo.write("polymo.toml", "release.rules = [\"published-code-is-installed\"]\n");
    repo.replace("apps/web/package.json", "\"ms\": \"^2.1.3\"", "\"ms\": \"workspace:*\"");
    repo.polymo_fails("release check", "@workspace/web uses the code of ms in this repo.");
}

#[test]
fn a_project_has_to_say_if_it_is_published() {
    let repo = Repo::new();
    repo.replace("packages/itoa/Cargo.toml", "publish = true\n", "");
    repo.replace("packages/ui/package.json", ", \"private\": true", "");
    repo.replace("packages/pydates/pyproject.toml", "published = true\n", "");
    repo.note("one", "itoa: patch\n\"@workspace/ui\": patch\npydates: patch", "");

    let output = repo.polymo_fails("release check", "itoa doesn't say if it's published.");
    assert!(output.contains("@workspace/ui doesn't say if it's published."), "{output}");
    assert!(output.contains("pydates doesn't say if it's published."), "{output}");
    assert_eq!(output.lines().count(), 3, "{output}");
    // It can't be released either, so nothing is uploaded by accident
    repo.polymo_fails("release version", "Set `publish` to true or false in its Cargo.toml.");

    repo.replace("packages/itoa/Cargo.toml", "license", "publish = false\nlicense");
    repo.replace("packages/ui/package.json", "\"1.0.0\"", "\"1.0.0\", \"private\": false");
    let classifiers = "classifiers = [\"Private :: Do Not Upload\"]\nrequires-python";
    repo.replace("packages/pydates/pyproject.toml", "requires-python", classifiers);
    repo.polymo_passes("release check");
}
