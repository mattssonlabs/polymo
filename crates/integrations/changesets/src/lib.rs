//! Notes like the ones of <https://changesets.dev>, so a repo can switch either way.

use std::{
    collections::BTreeMap,
    fmt::Write,
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail};
use polymo_release::{Bump, Change, Note, Problem, interfaces::NoteStore};
use polymo_workspace::Workspace;

pub struct Changesets {
    /// Relative to the root of the repo.
    pub folder: String,
}

impl Default for Changesets {
    fn default() -> Self {
        Self { folder: ".changeset".into() }
    }
}

impl NoteStore for Changesets {
    fn read<'a>(&self, workspace: &'a Workspace) -> Result<(Vec<Note<'a>>, Vec<Problem>)> {
        let folder = workspace.root.join(&self.folder);
        if !folder.exists() {
            return Ok((vec![], vec![]));
        }
        let mut names = vec![];
        for file in fs::read_dir(&folder)? {
            let name = file?.file_name().to_string_lossy().into_owned();
            if name.ends_with(".md") && name != "README.md" {
                names.push(name);
            }
        }
        names.sort();
        let (mut notes, mut problems) = (vec![], vec![]);
        for name in names {
            let file = format!("{}/{name}", self.folder);
            match parse(&file, &fs::read_to_string(folder.join(name))?, workspace) {
                Ok(note) => notes.push(note),
                Err(error) => problems.push(Problem::new(format!("{file}: {error:#}"), "")),
            }
        }
        Ok((notes, problems))
    }

    fn add(&self, workspace: &Workspace, changes: &[Change], text: &str) -> Result<String> {
        let mut content = String::from("---\n");
        for Change { project, bump } in changes {
            let bump = bump.map_or("none", Bump::name);
            writeln!(content, "\"{}\": {bump}", workspace.name_of(project))?;
        }
        content += "---\n";
        if !text.is_empty() {
            write!(content, "\n{text}\n")?;
        }
        let time = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let file = format!("{}/{time:x}.md", self.folder);
        fs::create_dir_all(workspace.root.join(&self.folder))?;
        fs::write(workspace.root.join(&file), content)?;
        Ok(file)
    }

    fn remove(&self, workspace: &Workspace, notes: &[Note]) -> Result<()> {
        for note in notes {
            fs::remove_file(workspace.root.join(&note.file))?;
        }
        Ok(())
    }
}

fn parse<'a>(file: &str, content: &str, workspace: &'a Workspace) -> Result<Note<'a>> {
    let content = content.replace("\r\n", "\n");
    let list = content.strip_prefix("---\n").and_then(|rest| {
        rest.split_once("\n---").filter(|(_, text)| text.is_empty() || text.starts_with('\n'))
    });
    let (list, text) = list.context("There's no list of projects between two --- lines.")?;
    let list: BTreeMap<String, String> =
        serde_saphyr::from_str(list).context("Can't read the list of projects")?;
    let mut changes = vec![];
    for (name, bump) in list {
        let Some(bump) = Bump::parse(&bump) else {
            bail!("{name} is {bump}, but has to be none, patch, minor or major.");
        };
        changes.push(Change { project: workspace.get(&name)?, bump });
    }
    Ok(Note { file: file.into(), changes, text: text.trim().into() })
}
