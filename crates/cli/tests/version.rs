//! Which projects get which version, and that every file is right afterwards.

mod support;

use support::Repo;

const NOTHING: &str = "No user-facing changes";

/// Every project, with its folder and first version.
const PROJECTS: [(&str, &str); 3] =
    [("packages/itoa", "1.0.0"), ("packages/prices", "1.0.0"), ("apps/api", "1.0.0")];

/// Checks that these projects were released, and that nothing happened to the others.
#[track_caller]
fn expect_releases(repo: &Repo, expected: &[(&str, &str, &str)]) {
    for (folder, first) in PROJECTS {
        let released = expected.iter().find(|(released, ..)| *released == folder);
        let version = released.map_or(first, |(_, version, _)| version);
        let manifest = repo.read(&format!("{folder}/Cargo.toml"));
        assert!(manifest.contains(&format!("version = \"{version}\"")), "{version} in {manifest}");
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
    assert!(repo.read("apps/api/Cargo.toml").contains("itoa = \"1.0\""));
    repo.pass("cargo", &["metadata", "--locked", "--format-version", "1"]);
}

#[test]
fn a_library_is_released_without_its_apps() {
    let repo = Repo::new();
    repo.note("one", "itoa: major", "New API");
    repo.polymo_passes("release version");
    let library = ("packages/itoa", "2.0.0", "New API");
    expect_releases(&repo, &[library]);

    // An app that's released later still keeps the version it has
    repo.note("two", "api: patch", "Fixed");
    repo.polymo_passes("release version");
    expect_releases(&repo, &[library, ("apps/api", "1.0.1", "Fixed")]);
}

#[test]
fn an_internal_package_releases_the_apps_that_use_it() {
    let repo = Repo::new();
    repo.note("rust", "prices: minor", "Prices in SEK");
    let output = repo.polymo_passes("release version");
    let expected = [("packages/prices", "1.1.0", "Prices in SEK"), ("apps/api", "1.0.1", NOTHING)];
    expect_releases(&repo, &expected);
    assert!(output.contains("api 1.0.1 (patch)"), "{output}");
    assert!(repo.read(".polymo/releases.json").contains("prices@1.1.0"));
    assert_eq!(repo.git("status --short .changeset"), "");
}

#[test]
fn a_text_only_reaches_the_projects_it_is_for() {
    let repo = Repo::new();
    repo.note("one", "prices: minor\napi: minor", "Prices in SEK");
    repo.note("two", "prices: patch\napi: none", "Smaller download");
    repo.polymo_passes("release version");
    let expected =
        [("packages/prices", "1.1.0", "Smaller download"), ("apps/api", "1.1.0", "Prices in SEK")];
    expect_releases(&repo, &expected);
    assert!(!repo.read("apps/api/CHANGELOG.md").contains("Smaller download"));
}

#[test]
fn a_note_without_a_text_still_releases() {
    let repo = Repo::new();
    repo.note("one", "prices: patch", "");
    repo.polymo_passes("release version");
    expect_releases(&repo, &["packages/prices", "apps/api"].map(|path| (path, "1.0.1", NOTHING)));
}

#[test]
fn a_project_can_be_held_back() {
    let repo = Repo::new();
    repo.write("polymo.toml", "release.hold-back = [\"api\"]\n");
    repo.note("api", "api: minor", "Not yet");
    repo.note("prices", "prices: patch", "Ready");
    repo.polymo_passes("release version");
    expect_releases(&repo, &[("packages/prices", "1.0.1", "Ready")]);
    assert!(repo.read(".changeset/api.md").contains("Not yet"));

    repo.note("both", "api: patch\nitoa: patch", "Mixed");
    repo.polymo_fails("release version", "both.md lists api, which is held back");
}

#[test]
fn problems_stop_a_release_before_anything_changes() {
    let repo = Repo::new();
    repo.note("typo", "itoa: hugee", "Oops");
    repo.note("unknown", "itao: patch", "Oops");
    let output = repo.polymo_fails("release version", "typo.md: itoa is hugee");
    assert!(output.contains("itoa is hugee, but has to be none, patch, minor or major."));
    assert!(output.contains("unknown.md: There's no project called itao."));
    assert!(!repo.root().join(".polymo").exists());
}
