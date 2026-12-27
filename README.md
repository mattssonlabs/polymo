# Polymo

Tools for repositories with projects in several languages.

**This is early work.** It isn't ready for others to use, nothing is published yet, and anything can change.

## Polymo Release

Turns notes about changes into new versions, changelogs and tags. It works for Rust projects in a Cargo workspace, and it finds them by itself.

A pull request adds a note, in the same format as [Changesets](https://changesets.dev):

```sh
polymo release add ui=minor web=minor admin=none -m "The date picker is faster"
```

```md
---
"ui": minor
"web": minor
"admin": none
---

The date picker is faster
```

Only the projects in the list get the text. A project that uses a changed one in the same repo is released too, and `none` says that nobody will notice anything there.

| Command | What it does |
| --- | --- |
| `polymo release add` | Adds a note |
| `polymo release check` | Fails if a pull request changes a project without a note, also when only a lockfile changes |
| `polymo release status` | Shows what the waiting notes will release |
| `polymo release version` | Writes the versions, changelogs and lockfiles |
| `polymo release publish` | Publishes what isn't published yet. `--dry-run` only shows it |

### When publishing fails halfway

Run `polymo release publish` again on the same commit. It asks the Git server what's already there, and only does the rest. If a project fails, the projects that use it wait, and everything else goes on.

`.polymo/releases.json` has the last release of every project. It's what `publish` works from, so nothing is published that wasn't in a release.

### Settings

Everything has a default. To change something, add a `polymo.toml` to the root of the repo:

```toml
[release]
main-branch = "main"
hold-back = ["admin"]
rules = ["changes-have-notes", "notes-list-users", "published-code-is-installed"]
```

## How it's built

| Folder | What's in it |
| --- | --- |
| [`crates/workspace`](crates/workspace) | The projects in a repo and which ones use each other. Every part of Polymo builds on it, so it knows nothing about releases |
| [`crates/release`](crates/release) | Polymo Release. Everything it needs from outside is behind an [interface](crates/release/src/interfaces) |
| [`crates/ecosystems`](crates/ecosystems) | One crate per language |
| [`crates/integrations`](crates/integrations) | Git and the note format |
| [`crates/support`](crates/support) | What several of those need, like running programs |
| [`crates/cli`](crates/cli) | The command line. [config.rs](crates/cli/src/config.rs) is the only place that knows which languages there are |

The parts can't reach around the interfaces, because they're separate crates that don't depend on each other.

## Work on it

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all
```
