//! Which projects get which version, and that every file is right afterwards.

mod support;

use support::Repo;

const NOTHING: &str = "No user-facing changes";

/// Every project, with its folder, manifest and first version. Go has no version in a file.
const PROJECTS: [(&str, &str, &str); 11] = [
    ("packages/ui", "package.json", "1.0.0"),
    ("apps/web", "package.json", "1.0.0"),
    ("apps/admin", "package.json", "1.0.0"),
    ("packages/ms", "package.json", "2.1.3"),
    ("packages/itoa", "Cargo.toml", "1.0.0"),
    ("packages/prices", "Cargo.toml", "1.0.0"),
    ("apps/api", "Cargo.toml", "1.0.0"),
    ("packages/greeting", "", "1.0.0"),
    ("apps/worker", "", "1.0.0"),
    ("packages/pydates", "pyproject.toml", "1.0.0"),
    ("apps/jobs", "pyproject.toml", "1.0.0"),
];

/// Checks that these projects were released, and that nothing happened to the others.
#[track_caller]
fn expect_releases(repo: &Repo, expected: &[(&str, &str, &str)]) {
    for (folder, manifest, first) in PROJECTS {
        let released = expected.iter().find(|(released, ..)| *released == folder);
        let version = released.map_or(first, |(_, version, _)| version);
        if !manifest.is_empty() {
            let manifest = repo.read(&format!("{folder}/{manifest}"));
            let versions =
                [format!("version\": \"{version}\""), format!("version = \"{version}\"")];
            assert!(
                versions.iter().any(|version| manifest.contains(version)),
                "{version} in {manifest}"
            );
        }
        let changelog = repo.read(&format!("{folder}/CHANGELOG.md"));
        match released {
            None => assert_eq!(changelog, "", "{folder} shouldn't be released"),
            Some((_, _, text)) => {
                assert!(changelog.contains(&format!("## {version}\n")), "{version} in {changelog}");
                assert!(changelog.contains(&format!("- {text}\n")), "{text} in {changelog}");
                assert_eq!(changelog.contains(NOTHING), *text == NOTHING, "{changelog}");
            }
        }
    }
    // Apps keep using the version of a published library that they have
    assert!(repo.read("apps/web/package.json").contains("\"ms\": \"^2.1.3\""));
    assert!(repo.read("apps/api/Cargo.toml").contains("itoa = \"1.0\""));
    repo.pass("pnpm", &["install", "--frozen-lockfile"]);
    repo.pass("cargo", &["metadata", "--locked", "--format-version", "1"]);
    repo.pass("uv", &["lock", "--check"]);
}

#[test]
fn a_library_is_released_without_its_apps() {
    let repo = Repo::new();
    repo.note("one", "ms: major\nitoa: major", "New API");
    repo.polymo_passes("release version");
    let libraries = [("packages/ms", "3.0.0", "New API"), ("packages/itoa", "2.0.0", "New API")];
    expect_releases(&repo, &libraries);

    // An app that's released later still keeps the version it has
    repo.note("two", "\"@workspace/web\": patch\napi: patch", "Fixed");
    repo.polymo_passes("release version");
    let apps = [("apps/web", "1.0.1", "Fixed"), ("apps/api", "1.0.1", "Fixed")];
    expect_releases(&repo, &[libraries, apps].concat());
}

#[test]
fn an_internal_package_releases_the_apps_that_use_it() {
    let repo = Repo::new();
    repo.note("rust", "prices: minor", "Prices in SEK");
    repo.note("go", "greeting: minor", "A warmer greeting");
    repo.note("python", "pydates: minor", "Dates before 1970");
    let output = repo.polymo_passes("release version");
    expect_releases(
        &repo,
        &[
            ("packages/prices", "1.1.0", "Prices in SEK"),
            ("apps/api", "1.0.1", NOTHING),
            ("packages/greeting", "1.1.0", "A warmer greeting"),
            ("apps/worker", "1.0.1", NOTHING),
            ("packages/pydates", "1.1.0", "Dates before 1970"),
            ("apps/jobs", "1.0.1", NOTHING),
        ],
    );
    assert!(output.contains("worker 1.0.1 (patch)"), "{output}");
    assert!(repo.read(".polymo/releases.json").contains("packages/greeting/v1.1.0"));
    assert_eq!(repo.git("status --short .changeset"), "");
}

#[test]
fn a_text_only_reaches_the_projects_it_is_for() {
    let repo = Repo::new();
    let changes = "\"@workspace/ui\": minor\n\"@workspace/web\": minor\n\"@workspace/admin\": none";
    repo.note("one", changes, "The date picker is faster");
    repo.polymo_passes("release version");
    expect_releases(
        &repo,
        &[
            ("packages/ui", "1.1.0", "The date picker is faster"),
            ("apps/web", "1.1.0", "The date picker is faster"),
            ("apps/admin", "1.0.1", NOTHING),
        ],
    );
}

#[test]
fn a_note_without_a_text_still_releases() {
    let repo = Repo::new();
    repo.note("one", "\"@workspace/ui\": patch", "");
    repo.polymo_passes("release version");
    let expected = ["packages/ui", "apps/web", "apps/admin"].map(|path| (path, "1.0.1", NOTHING));
    expect_releases(&repo, &expected);
}

#[test]
fn a_project_can_be_held_back() {
    let repo = Repo::new();
    repo.write("polymo.toml", "release.hold-back = [\"@workspace/web\"]\n");
    repo.note("web", "\"@workspace/web\": minor", "Not yet");
    repo.note("ui", "\"@workspace/ui\": patch", "Ready");
    repo.polymo_passes("release version");
    expect_releases(&repo, &[("packages/ui", "1.0.1", "Ready"), ("apps/admin", "1.0.1", NOTHING)]);
    assert!(repo.read(".changeset/web.md").contains("Not yet"));

    repo.note("both", "\"@workspace/web\": patch\nms: patch", "Mixed");
    repo.polymo_fails("release version", "both.md lists @workspace/web, which is held back");
}

#[test]
fn problems_stop_a_release_before_anything_changes() {
    let repo = Repo::new();
    repo.note("major", "greeting: major", "New API");
    repo.note("typo", "ms: hugee", "Oops");
    repo.note("unknown", "itao: patch", "Oops");
    let output = repo.polymo_fails("release version", "example.com/demo/packages/greeting/v2");
    assert!(output.contains("typo.md: ms is hugee, but has to be none, patch, minor or major."));
    assert!(output.contains("unknown.md: There's no project called itao."));
    assert!(!repo.root().join(".polymo").exists());
}
