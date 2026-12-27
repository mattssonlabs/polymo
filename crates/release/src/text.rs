//! What Polymo Release writes on pull requests.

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
