use std::{
    error::Error,
    ffi::OsStr,
    fmt,
    io::Write,
    path::Path,
    process::{Command, Stdio},
    thread,
};

use anyhow::{Context, Result};

/// Runs a program without a shell.
pub struct Run {
    command: Command,
    input: Vec<u8>,
}

/// A program that ran, but failed.
#[derive(Debug)]
pub struct CommandError {
    pub command: String,
    pub code: Option<i32>,
    /// What it printed, errors included.
    pub output: String,
}

impl fmt::Display for CommandError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "`{}` failed:\n{}", self.command, self.output.trim())
    }
}

impl Error for CommandError {}

impl Run {
    pub fn new(program: impl AsRef<OsStr>, folder: &Path) -> Self {
        let mut command = Command::new(program);
        command.current_dir(folder);
        Self { command, input: vec![] }
    }

    #[must_use]
    pub fn args(mut self, args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Self {
        self.command.args(args);
        self
    }

    #[must_use]
    pub fn env(mut self, name: &str, value: &str) -> Self {
        self.command.env(name, value);
        self
    }

    /// What the program reads from its standard input. Nothing by default.
    #[must_use]
    pub fn input(mut self, input: impl Into<Vec<u8>>) -> Self {
        self.input = input.into();
        self
    }

    /// Returns what it prints. Fails with a [`CommandError`] if the program does.
    pub fn output(mut self) -> Result<String> {
        let name = self.command.get_program().to_string_lossy().into_owned();
        let args = self.command.get_args().map(OsStr::to_string_lossy);
        let command = [name.as_str().into()].into_iter().chain(args).collect::<Vec<_>>().join(" ");
        let mut child = self
            .command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("Can't run {name}. Is it installed?"))?;
        let mut stdin = child.stdin.take().expect("stdin should be piped");
        // A program can print before it has read everything, so both have to happen at once. It
        // can also stop without reading, which isn't an error here.
        let writer = thread::spawn(move || drop(stdin.write_all(&self.input)));
        let output = child.wait_with_output()?;
        let _ = writer.join();
        let printed = String::from_utf8_lossy(&output.stdout).into_owned();
        if output.status.success() {
            return Ok(printed);
        }
        let errors = String::from_utf8_lossy(&output.stderr);
        let output =
            CommandError { command, code: output.status.code(), output: printed + &errors };
        Err(output.into())
    }
}
