# Polymo

Tools for repositories with projects in several languages.

**This is early work.** It isn't ready for others to use, nothing is published yet, and anything can change.

## Polymo Release

Turns notes about changes into new versions, changelogs and tags. It works for Rust projects in a Cargo workspace, and it finds them by itself.

A pull request adds a note, in the format of [Changesets](https://changesets.dev):

```sh
polymo release add ui=minor web=minor admin=none -m "The date picker is faster"
```

```md
---
"cargo:ui": minor
"cargo:web": minor
"cargo:admin": none
---

The date picker is faster
```

Only the projects in the list get the text. Every project has an id with its language, like `cargo:web`. The name is enough when no other language has a project with the same one.

- **Every changed project needs a note.** `none` says that nobody will notice the change, like for a refactor or a new linter. It doesn't release the project, so the change goes out with its next release.
- **A new version also releases the projects that depend on the code in the repo,** because that's how they get it. `none` then says that nobody will notice anything there. An app that installs a published version from a registry keeps the version it has.
- **An upgrade that only changes a lockfile doesn't need a note.** It goes out with the next release. Add a note if people should get it now.

| Command | What it does |
| --- | --- |
| `polymo release add` | Adds a note |
| `polymo release validate` | Fails if a pull request changes a project without a note |
| `polymo release status` | Shows what the waiting notes will release |
| `polymo release version` | Writes the versions, changelogs and lockfiles |
| `polymo release publish` | Publishes what isn't published yet. `--dry-run` only shows it |

### When publishing fails halfway

Run `polymo release publish` again on the same commit. It asks the Git server what's already there, and only does the rest. If a project fails, the projects that depend on it wait, and everything else goes on.

`.polymo/releases.json` has the last release of every project. It's what `publish` works from, so nothing is published that wasn't in a release.

### Settings

Everything has a default. To change something, add a `polymo.toml` to the root of the repo:

```toml
[release]
main-branch = "main"
hold-back = ["admin"]
rules = ["changes-have-notes", "notes-list-dependents", "published-code-is-installed"]
```

## How it's built

| Folder | What's in it |
| --- | --- |
| [`crates/dependencies`](crates/dependencies) | A generic dependency graph with topological sorting and cycle detection |
| [`crates/workspace`](crates/workspace) | A monorepo model with project discovery and dependencies across languages |
| [`crates/release`](crates/release) | A release planner with semantic versioning and automatic bumps for dependents |
| [`crates/ecosystems`](crates/ecosystems) | One crate per language |
| [`crates/integrations`](crates/integrations) | Git and the note format |
| [`crates/support`](crates/support) | Running programs and editing manifests |
| [`crates/cli`](crates/cli) | The command line, where [config.rs](crates/cli/src/config.rs) puts the parts together |

## Work on it

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all
```
