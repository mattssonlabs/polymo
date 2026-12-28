# Polymo

Tools for repositories with projects in several languages.

**This is early work.** It isn't ready for others to use, nothing is published yet, and anything can change.

## How it's built

| Folder | What's in it |
| --- | --- |
| [`crates/dependencies`](crates/dependencies) | A generic dependency graph with topological sorting and cycle detection |
| [`crates/workspace`](crates/workspace) | A monorepo model with project discovery and dependencies across languages |
| [`crates/release`](crates/release) | A release planner with semantic versioning and automatic bumps for dependents |
| [`crates/ecosystems`](crates/ecosystems) | One crate per language |
| [`crates/process`](crates/process) | A process runner with captured output and readable errors |
| [`crates/toml`](crates/toml) | A TOML editor that keeps comments, order and spacing |

## Work on it

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all
```
