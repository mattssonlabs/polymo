//! Tasks written in Markdown files, inspired by [xc](https://xcfile.dev). The heading is the name,
//! the text is the documentation, and the code is what runs.

use std::{fs, path::Path};

use anyhow::{Context, Result, bail};
use polymo_run::{Requirement, Scope, Task, TaskList, TaskSource, Whose};
use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};

/// Reads the sections called "Tasks", or "Tasks for …", in files with these names.
pub struct Markdown {
    pub files: Vec<String>,
}

impl TaskSource for Markdown {
    fn find_tasks(&self, root: &Path, folders: &[&str]) -> Result<Vec<TaskList>> {
        let mut lists = vec![];
        for folder in folders {
            for name in &self.files {
                let path = root.join(folder).join(name);
                if path.exists() {
                    let file =
                        if *folder == "." { name.clone() } else { format!("{folder}/{name}") };
                    lists.extend(parse(&fs::read_to_string(path)?, &file, folder)?);
                }
            }
        }
        Ok(lists)
    }
}

enum Block {
    Heading(usize, String),
    Paragraph(String),
    Code(String, String),
}

/// The parts of a file that matter here, with their lines.
fn read_blocks(content: &str) -> Vec<(usize, Block)> {
    let mut blocks = vec![];
    let mut text = String::new();
    let mut language = String::new();
    for (event, range) in Parser::new(content).into_offset_iter() {
        let line = content[..range.start].matches('\n').count() + 1;
        match event {
            Event::Start(Tag::Heading { .. } | Tag::Paragraph) => text.clear(),
            Event::Start(Tag::CodeBlock(kind)) => {
                text.clear();
                language = match kind {
                    CodeBlockKind::Fenced(language) => language.to_string(),
                    CodeBlockKind::Indented => String::new(),
                };
            }
            Event::Text(part) | Event::Code(part) => text.push_str(&part),
            Event::SoftBreak | Event::HardBreak => text.push('\n'),
            Event::End(TagEnd::Heading(level)) => {
                blocks.push((line, Block::Heading(level as usize, text.clone())));
            }
            Event::End(TagEnd::Paragraph) => blocks.push((line, Block::Paragraph(text.clone()))),
            Event::End(TagEnd::CodeBlock) => {
                blocks.push((line, Block::Code(language.clone(), text.clone())));
            }
            _ => {}
        }
    }
    blocks
}

fn read_requirement(text: &str) -> Requirement {
    let (task, whose) = match text.split_once(" in ") {
        None => (text, Whose::Own),
        Some((task, "used projects")) => (task, Whose::UsedProjects),
        Some((task, project)) => (task, Whose::Project(project.trim().into())),
    };
    Requirement { task: task.trim().into(), whose }
}

fn read_values(text: &str) -> impl Iterator<Item = &str> {
    text.split(',').map(str::trim).filter(|value| !value.is_empty())
}

fn parse(content: &str, file: &str, folder: &str) -> Result<Vec<TaskList>> {
    let mut lists: Vec<TaskList> = vec![];
    // The level of the "Tasks" heading we're in
    let mut section: Option<usize> = None;
    for (line, block) in read_blocks(content) {
        if let Block::Heading(level, text) = &block {
            if section.is_none_or(|section| *level <= section) {
                let is_tasks = text == "Tasks" || text.starts_with("Tasks for ");
                section = is_tasks.then_some(*level);
                if is_tasks {
                    lists.push(TaskList { scope: Scope::Folder(folder.into()), tasks: vec![] });
                }
            } else if section == Some(level - 1) {
                lists.last_mut().context("a section has a list")?.tasks.push(Task {
                    name: text.clone(),
                    description: String::new(),
                    requires: vec![],
                    script: None,
                    written_in: format!("{file}:{line}"),
                });
            }
            continue;
        }
        let (Some(_), Some(list)) = (section, lists.last_mut()) else { continue };
        match (block, list.tasks.last_mut()) {
            (Block::Paragraph(text), None) => {
                if let Some(projects) = text.strip_prefix("Projects:") {
                    if folder != "." {
                        bail!("{file}:{line}: only a file in the root can have tasks for others.");
                    }
                    list.scope = Scope::Projects(read_values(projects).map(Into::into).collect());
                }
            }
            (Block::Paragraph(text), Some(task)) => {
                if let Some(requires) = text.strip_prefix("Requires:") {
                    task.requires.extend(read_values(requires).map(read_requirement));
                } else if task.description.is_empty() {
                    task.description = text.replace('\n', " ");
                }
            }
            // Other languages are only examples
            (Block::Code(language, code), Some(task)) if language == "sh" => {
                task.script.get_or_insert_default().push_str(&code);
            }
            _ => {}
        }
    }
    for task in lists.iter().flat_map(|list| &list.tasks) {
        if task.script.is_none() && task.requires.is_empty() {
            bail!("{}: {} has no `sh` code and requires nothing.", task.written_in, task.name);
        }
    }
    Ok(lists)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_tasks_and_ignores_the_rest() {
        let content = "# Prices\n\n```sh\nrm -rf /\n```\n\n## Tasks\n\nText.\n\n### build\n\nCompiles it\nto `wasm`.\n\nRequires: codegen, build in used projects, migrate in apps/api\n\n```sh\none\n```\n\nThen:\n\n```sh\ntwo\n```\n\n```json\n{}\n```\n\n#### Why\n\nBecause.\n\n## License\n\n### not-a-task\n";
        let lists = parse(content, "README.md", "packages/prices").unwrap();
        let [TaskList { scope: Scope::Folder(folder), tasks }] = &lists[..] else { panic!() };
        assert_eq!(folder, "packages/prices");
        let requires = [
            Requirement { task: "codegen".into(), whose: Whose::Own },
            Requirement { task: "build".into(), whose: Whose::UsedProjects },
            Requirement { task: "migrate".into(), whose: Whose::Project("apps/api".into()) },
        ];
        let expected = Task {
            name: "build".into(),
            description: "Compiles it to wasm.".into(),
            requires: requires.into(),
            script: Some("one\ntwo\n".into()),
            written_in: "README.md:11".into(),
        };
        assert_eq!(tasks, &[expected]);
    }

    #[test]
    fn refuses_a_task_without_code() {
        let error = parse("## Tasks\n### build\nSoon.\n", "README.md", ".").unwrap_err();
        assert_eq!(error.to_string(), "README.md:2: build has no `sh` code and requires nothing.");
    }
}
