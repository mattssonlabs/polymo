//! What the graph of a repo looks like, with dependencies in and between languages.

mod support;

use std::collections::BTreeMap;

use support::Repo;

fn load() -> Repo {
    let repo = Repo::new();
    repo.write("polymo.toml", "[dependencies]\n\"@workspace/web\" = [\"prices\"]\n");
    repo
}

#[test]
fn shows_the_dependencies_of_every_project() {
    let expected = "\
cargo:api              depends on cargo:prices
cargo:itoa
cargo:prices
go:greeting
go:worker              depends on go:greeting
node:@workspace/admin  depends on node:@workspace/ui
node:@workspace/ui
node:@workspace/web    depends on cargo:prices, node:@workspace/ui
node:demo
node:ms
python:jobs            depends on python:pydates
python:pydates
";
    assert_eq!(load().polymo_passes("graph"), expected);
}

#[test]
fn draws_an_arrow_to_every_dependency() {
    let diagram = load().polymo_passes("graph --format mermaid");
    let mut names = BTreeMap::new();
    let mut arrows = vec![];
    for line in diagram.lines().skip(1) {
        let line = line.trim();
        if let Some((dependent, dependency)) = line.split_once(" --> ") {
            arrows.push((names[dependent], names[dependency]));
        } else {
            let (id, name) = line.strip_suffix("\"]").unwrap().split_once("[\"").unwrap();
            names.insert(id, name);
        }
    }
    assert!(diagram.starts_with("graph TD\n"), "{diagram}");
    assert_eq!(names.len(), 12, "{diagram}");
    let expected = [
        ("cargo:api", "cargo:prices"),
        ("go:worker", "go:greeting"),
        ("node:@workspace/admin", "node:@workspace/ui"),
        ("node:@workspace/web", "cargo:prices"),
        ("node:@workspace/web", "node:@workspace/ui"),
        ("python:jobs", "python:pydates"),
    ];
    assert_eq!(arrows, expected);
}
