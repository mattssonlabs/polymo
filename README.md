# Polymo

Tools for repositories with projects in several languages.

**This is early work.** It isn't ready for others to use, nothing is published yet, and anything can change.

## How it's built

| Folder | What's in it |
| --- | --- |
| [`crates/workspace`](crates/workspace) | The projects in a repo and which ones use each other. Every part of Polymo builds on it, so it knows nothing about releases |
| [`crates/release`](crates/release) | Polymo Release, which turns notes about changes into new versions. Everything it needs from outside is behind an [interface](crates/release/src/interfaces) |
| [`crates/ecosystems`](crates/ecosystems) | One crate per language |
| [`crates/support`](crates/support) | What several of those need, like running programs |

The parts can't reach around the interfaces, because they're separate crates that don't depend on each other.

## Work on it

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all
```
