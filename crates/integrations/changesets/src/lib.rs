use std::{
    collections::BTreeMap,
    fmt::Write,
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result};
use polymo_release::{Bump, Change, ProjectBump, ValidationIssue, interfaces::NoteStore};
use polymo_workspace::Workspace;
use relative_path::{RelativePath, RelativePathBuf};

/// Reads the notes of <https://changesets.dev> too, so a repo can switch to Polymo and keep them.
pub struct Changesets {
    pub folder: RelativePathBuf,
}

impl Default for Changesets {
    fn default() -> Self {
        Self { folder: ".changeset".into() }
    }
}

impl NoteStore for Changesets {
    fn read<'a>(
        &self,
        workspace: &'a Workspace,
    ) -> Result<(Vec<Change<'a>>, Vec<ValidationIssue>)> {
        let folder = self.folder.to_path(&workspace.root);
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
        let (mut changes, mut issues) = (vec![], vec![]);
        for name in names {
            let file = self.folder.join(&name);
            match parse(&file, &fs::read_to_string(folder.join(name))?, workspace) {
                Ok(change) => changes.push(change),
                Err(error) => issues.push(ValidationIssue::new(format!("{file}: {error:#}"))),
            }
        }
        Ok((changes, issues))
    }

    fn add(
        &self,
        workspace: &Workspace,
        bumps: &[ProjectBump],
        description: &str,
    ) -> Result<RelativePathBuf> {
        let mut content = String::from("---\n");
        for ProjectBump { project, bump } in bumps {
            let bump = bump.map_or("none", Bump::name);
            writeln!(content, "\"{}\": {bump}", project.id())?;
        }
        content += "---\n";
        if !description.is_empty() {
            write!(content, "\n{description}\n")?;
        }
        let time = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let file = self.folder.join(format!("{time:x}.md"));
        fs::create_dir_all(self.folder.to_path(&workspace.root))?;
        fs::write(file.to_path(&workspace.root), content)?;
        Ok(file)
    }

    fn remove(&self, workspace: &Workspace, changes: &[Change]) -> Result<()> {
        for change in changes {
            fs::remove_file(change.file.to_path(&workspace.root))?;
        }
        Ok(())
    }
}

fn parse<'a>(file: &RelativePath, content: &str, workspace: &'a Workspace) -> Result<Change<'a>> {
    let content = content.replace("\r\n", "\n");
    let list = content.strip_prefix("---\n").and_then(|rest| {
        rest.split_once("\n---").filter(|(_, rest)| rest.is_empty() || rest.starts_with('\n'))
    });
    let (list, description) = list.context("There's no list of projects between two --- lines.")?;
    let list: BTreeMap<String, String> =
        serde_saphyr::from_str(list).context("Can't read the list of projects")?;
    let mut bumps = vec![];
    for (name, bump) in list {
        let project = workspace.get(&name)?;
        let bump = Bump::parse(&bump).with_context(|| format!("Can't read the type of {name}"))?;
        bumps.push(ProjectBump { project, bump });
    }
    Ok(Change { file: file.into(), description: description.trim().into(), bumps })
}
