# Polymo

Tools for repositories with projects in several languages.

**This is early work.** It isn't ready for others to use, nothing is published yet, and anything can change.

## How it's built

| Folder | What's in it |
| --- | --- |
| [`crates/dependencies`](crates/dependencies) | What depends on what, and in which order. Works for anything, so it knows nothing about projects |
| [`crates/workspace`](crates/workspace) | The projects in a repo and how they depend on each other. Every part of Polymo builds on it, so it knows nothing about releases |

## Work on it

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all
```
