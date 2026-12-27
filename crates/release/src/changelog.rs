use std::{fs, path::Path};

use anyhow::Result;

use crate::{Bump, Release, ReleaseNote};

/// Writes the release notes of a version, without a heading for the version itself.
pub trait Format {
    fn format(&self, release: &Release) -> String;
}

/// Groups the notes by how big the change is. The same format as Changesets, so changelogs look
/// alike before and after switching.
pub struct ByType;

impl Format for ByType {
    fn format(&self, release: &Release) -> String {
        if release.notes.is_empty() {
            return "### Patch Changes\n\n- No user-facing changes".into();
        }
        let groups = [(Bump::Major, "Major"), (Bump::Minor, "Minor"), (Bump::Patch, "Patch")];
        let sections: Vec<_> = groups
            .into_iter()
            .filter_map(|(bump, title)| {
                let notes = release.notes.iter().filter(|note| note.bump == bump);
                let items: Vec<_> = notes
                    .map(|ReleaseNote { description, .. }| to_list_item(description))
                    .collect();
                (!items.is_empty()).then(|| format!("### {title} Changes\n\n{}", items.join("\n")))
            })
            .collect();
        sections.join("\n\n")
    }
}

fn to_list_item(text: &str) -> String {
    let lines: Vec<_> = text
        .lines()
        .map(|line| if line.is_empty() { String::new() } else { format!("  {line}") })
        .collect();
    format!("- {}", lines.join("\n").trim_start())
}

pub fn update_changelog(folder: &Path, release: &Release, format: &dyn Format) -> Result<()> {
    let file = folder.join("CHANGELOG.md");
    let content = if file.exists() {
        fs::read_to_string(&file)?
    } else {
        format!("# {}\n", release.project.name)
    };
    let entry = format!("## {}\n\n{}\n", release.version, format.format(release));
    Ok(fs::write(file, add_entry(&content, &entry))?)
}

/// Puts an entry above the previous version, and below whatever introduces the changelog.
fn add_entry(content: &str, entry: &str) -> String {
    match content.find("\n## ") {
        Some(index) => {
            let (introduction, previous) = content.split_at(index + 1);
            format!("{introduction}{entry}\n{previous}")
        }
        None => format!("{}\n\n{entry}", content.trim_end()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_the_newest_version_first() {
        let first = add_entry("# web\n", "## 1.0.0\n\n- One\n");
        assert_eq!(first, "# web\n\n## 1.0.0\n\n- One\n");
        let second = add_entry(&first, "## 1.1.0\n\n- Two\n");
        assert_eq!(second, "# web\n\n## 1.1.0\n\n- Two\n\n## 1.0.0\n\n- One\n");
    }

    #[test]
    fn keeps_paragraphs_in_the_list_item() {
        assert_eq!(to_list_item("Faster\n\nMuch faster"), "- Faster\n\n  Much faster");
    }
}
