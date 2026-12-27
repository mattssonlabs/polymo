//! A repo with TypeScript, Rust, Go and Python, in a temporary folder.
#![allow(dead_code, reason = "not every test file needs everything")]

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use tempfile::TempDir;

pub mod server;

pub struct Repo {
    /// Removes the folder when the test ends.
    folder: TempDir,
    env: Vec<(String, String)>,
}

pub struct Output {
    pub success: bool,
    pub text: String,
}

impl Repo {
    /// Copies `tests/project`, with a Git server next to it.
    pub fn new() -> Self {
        let repo = Self { folder: tempfile::tempdir().unwrap(), env: vec![] };
        let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/project");
        copy(&project, &repo.root());
        repo.git("init -q -b main");
        repo.git("config user.name test");
        repo.git("config user.email test@localhost");
        repo.git("init -q --bare ../server.git");
        repo.git("remote add origin ../server.git");
        repo.commit();
        for tag in ["packages/greeting/v1.0.0", "apps/worker/v1.0.0"] {
            repo.git(&format!("tag {tag}"));
        }
        repo.git("push -q origin main --tags");
        repo
    }

    pub fn root(&self) -> PathBuf {
        self.folder.path().join("repo")
    }

    pub fn set_env(&mut self, name: &str, value: &str) {
        self.env.push((name.into(), value.into()));
    }

    pub fn read(&self, file: &str) -> String {
        fs::read_to_string(self.root().join(file)).unwrap_or_default()
    }

    pub fn write(&self, file: &str, content: &str) {
        let file = self.root().join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }

    pub fn replace(&self, file: &str, from: &str, to: &str) {
        let content = self.read(file);
        assert!(content.contains(from), "{file} doesn't contain {from}");
        self.write(file, &content.replace(from, to));
    }

    pub fn note(&self, name: &str, changes: &str, text: &str) {
        self.write(&format!(".changeset/{name}.md"), &format!("---\n{changes}\n---\n\n{text}\n"));
    }

    pub fn run(&self, program: &str, args: &[&str]) -> Output {
        let output = Command::new(program)
            .args(args)
            .current_dir(self.root())
            .envs(self.env.iter().map(|(name, value)| (name, value)))
            .output()
            .unwrap();
        let text = [output.stdout, output.stderr].concat();
        Output { success: output.status.success(), text: String::from_utf8(text).unwrap() }
    }

    pub fn git(&self, args: &str) -> String {
        self.pass("git", &args.split(' ').collect::<Vec<_>>())
    }

    pub fn commit(&self) {
        self.git("add -A");
        self.git("commit -q --allow-empty -m test");
    }

    pub fn polymo(&self, args: &str) -> Output {
        self.run(env!("CARGO_BIN_EXE_polymo"), &args.split(' ').collect::<Vec<_>>())
    }

    #[track_caller]
    pub fn pass(&self, program: &str, args: &[&str]) -> String {
        let Output { success, text } = self.run(program, args);
        assert!(success, "{program} {args:?} failed:\n{text}");
        text
    }

    #[track_caller]
    pub fn polymo_passes(&self, args: &str) -> String {
        let Output { success, text } = self.polymo(args);
        assert!(success, "polymo {args} failed:\n{text}");
        text
    }

    #[track_caller]
    pub fn polymo_fails(&self, args: &str, reason: &str) -> String {
        let Output { success, text } = self.polymo(args);
        assert!(!success, "polymo {args} should fail:\n{text}");
        assert!(text.contains(reason), "expected {reason:?} in:\n{text}");
        text
    }

    /// The tags on the server, sorted by name.
    pub fn tags(&self) -> Vec<String> {
        let refs = self.git("ls-remote --tags origin");
        refs.lines().map(|line| line.split_once("refs/tags/").unwrap().1.to_string()).collect()
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}
