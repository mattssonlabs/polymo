# Polymo

Tools for repositories with projects in several languages.

**This is early work.** It isn't ready for others to use, and anything can change. There are only early builds.

## Install

[Releases](https://github.com/mattssonlabs/polymo/releases) have builds for Linux and macOS, for x86-64 and ARM. Every build is a single program called `polymo`.

[proto](https://moonrepo.dev/proto) can install it, with this in `.prototools`:

```toml
polymo = "0.0.0"

[plugins.tools]
polymo = "https://github.com/mattssonlabs/polymo/releases/download/v0.0.0/proto-plugin.toml"
```

Polymo runs each language's own tools, so those need to be installed too.

Version 0.0.0 is older than what this page describes, and some commands and settings have other names there. Use [its own README](https://github.com/mattssonlabs/polymo/blob/v0.0.0/README.md) with it.

## Polymo Release

Turns notes about changes into new versions, changelogs, tags and published packages. It works the same for JavaScript and TypeScript (pnpm), Rust (Cargo), Go, and Python (uv), and it finds the projects by itself.

A pull request adds a note, in the format of [Changesets](https://changesets.dev):

```sh
polymo release add ui=minor web=minor admin=none -m "The date picker is faster"
```

```md
---
"node:ui": minor
"node:web": minor
"node:admin": none
---

The date picker is faster
```

Only the projects in the list get the text. Every project has an id with its language, like `node:web`. The name is enough when no other language has a project with the same one.

- **Every changed project needs a note.** `none` says that nobody will notice the change, like for a refactor or a new linter. It doesn't release the project, so the change goes out with its next release.
- **A new version also releases the projects that depend on the code in the repo,** because that's how they get it. `none` then says that nobody will notice anything there. An app that installs a published version from a registry keeps the version it has.
- **An upgrade that only changes a lockfile doesn't need a note.** It goes out with the next release. Add a note if people should get it now.

| Command | What it does |
| --- | --- |
| `polymo release add` | Adds a note |
| `polymo release validate` | Fails if a pull request changes a project without a note, or if a project doesn't say whether it's public or private |
| `polymo release preview` | Shows the release notes that a pull request adds, or comments them with `--comment <number>` |
| `polymo release status` | Shows what the waiting notes will release |
| `polymo release version` | Writes the versions, changelogs and lockfiles |
| `polymo release pull-request` | Does the same on a branch, and creates or updates the pull request for it |
| `polymo release publish` | Publishes what isn't published yet. `--dry-run` only shows it |

### Before merging the release pull request

Make sure it's up to date with the main branch. If something else was merged after `polymo release pull-request` last ran, that change goes out with the release, but its note only shows up in the next one. Most Git hosts have a setting that requires a branch to be up to date before it's merged.

### Public and private projects

Most languages publish a project unless it says otherwise. Polymo wants every project with a version to say if it's public or private, so that an app isn't uploaded because someone forgot a setting:

| Language | Where | Public | Private |
| --- | --- | --- | --- |
| JavaScript and TypeScript | `package.json` | `"private": false`, or any `publishConfig` | `"private": true` |
| Rust | `Cargo.toml` | `publish = true`, or a list of registries | `publish = false` |
| Python | `pyproject.toml` | `visibility = "public"` under `[tool.polymo]` | `visibility = "private"` under `[tool.polymo]`, or a `Private ::` classifier |
| Go | `polymo.toml` | Listed in `public` under `[go]` | Everything else |

### When publishing fails halfway

Run `polymo release publish` again on the same commit. It asks every registry, and the Git server, what they already have, and only does the rest. If a project fails, the projects that depend on it wait, and everything else goes on.

`.polymo/releases.json` has the last release of every project. It's what `publish` works from, so nothing is published that wasn't in a release. It's also where Polymo keeps the versions of Go modules until they're tagged.

### Settings

Everything has a default. To change something, add a `polymo.toml` to the root of the repo:

```toml
# The ones that no manifest can list. The website depends on a Rust package here.
[dependencies]
web = ["prices"]

[go]
# The folders of public modules. Go has no setting for it.
public = ["packages/dates"]

[release]
main-branch = "main"
hold-back = ["admin"]
rules = ["changes-have-notes", "notes-list-dependents", "published-code-is-installed"]
targets = [
    { name = "deploy", projects = ["apps/web"], command = ["pnpm", "run", "deploy"] },
    "git-tag",
    "github-release",
]
```

### Add a language or a rule

A script in any language can add one, without compiling anything:

```toml
[scripts]
elixir = { command = ["python3", "tools/elixir.py"] }

[release]
rules = ["changes-have-notes", { command = ["python3", "tools/my_rule.py"] }]
```

Polymo starts the script for each question, with JSON on its standard input like `{ "protocol": 1, "method": "findProjects" }`, and reads the answer as JSON. The questions are described in [ecosystem.rs](crates/integrations/scripts/src/ecosystem.rs) and [rule.rs](crates/integrations/scripts/src/rule.rs), and [scripts.rs](crates/cli/tests/scripts.rs) has a small example of both.

## How it's built

| Folder | What's in it |
| --- | --- |
| [`crates/dependencies`](crates/dependencies) | A generic dependency graph with topological sorting and cycle detection |
| [`crates/workspace`](crates/workspace) | A monorepo model with project discovery and dependencies across languages |
| [`crates/release`](crates/release) | A release planner with semantic versioning and automatic bumps for dependents |
| [`crates/ecosystems`](crates/ecosystems) | One crate per language |
| [`crates/integrations`](crates/integrations) | Git, GitHub, the note format, and scripts |
| [`crates/support`](crates/support) | Running programs and editing manifests |
| [`crates/cli`](crates/cli) | The command line, where [config.rs](crates/cli/src/config.rs) puts the parts together |

## Work on it

The tests need Node.js, pnpm, Rust, Go, uv and Python. They never publish anything: [server.rs](crates/cli/tests/support/server.rs) stands in for npm, crates.io, PyPI and GitHub.

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all
```
