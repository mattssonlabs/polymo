# Polymo

Tools for repositories with projects in several languages.

**This is early work.** It isn't ready for others to use, nothing is published yet, and anything can change.

## How it's built

| Folder | What's in it |
| --- | --- |
| [`crates/dependencies`](crates/dependencies) | Sorts things by what they depend on, and finds circular dependencies |
| [`crates/workspace`](crates/workspace) | Finds the projects in a repository, and what they depend on |
| [`crates/release`](crates/release) | Plans how changes become releases |

## Work on it

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all
```
