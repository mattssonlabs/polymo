//! What Polymo Release writes on pull requests.

use std::fmt::Write;

use polymo_workspace::Workspace;

use crate::{Format, Release};

fn section(release: &Release, title: &str, format: &dyn Format) -> String {
    // One level deeper than in a changelog
    let notes = format.format(release).replace("\n#", "\n##");
    let notes = if notes.starts_with('#') { format!("#{notes}") } else { notes };
    format!("\n### {title}\n\n{notes}\n")
}

/// The text of the pull request that releases everything.
pub fn describe_releases(
    releases: &[Release],
    workspace: &Workspace,
    format: &dyn Format,
) -> String {
    let mut text = String::from(
        "Merging this releases the versions below, once all checks have passed. To change a note, edit its file on the main branch.\n\n## Releases\n",
    );
    for release in releases {
        let title = format!("`{}` {}", workspace.name_of(release.project), release.version);
        text += &section(release, &title, format);
    }
    text
}

/// The text of a comment about what a pull request adds to the next release.
pub fn describe_change(releases: &[Release], workspace: &Workspace, format: &dyn Format) -> String {
    if releases.is_empty() {
        return "**This pull request doesn't release anything.**\n".into();
    }
    let (silent, noticed): (Vec<_>, Vec<_>) =
        releases.iter().partition(|release| release.texts.is_empty());
    let mut text = String::new();
    if !silent.is_empty() {
        let name = |release: &&Release| format!("`{}`", workspace.name_of(release.project));
        let names: Vec<_> = silent.iter().map(name).collect();
        let names = names.join(", ");
        let _ =
            writeln!(text, "> [!WARNING]\n> No user-facing changes in {names}. Is that right?\n");
    }
    if !noticed.is_empty() {
        text += "## Release notes\n";
    }
    for release in noticed {
        let title = format!("`{}` ({})", workspace.name_of(release.project), release.bump.name());
        text += &section(release, &title, format);
    }
    text
}
