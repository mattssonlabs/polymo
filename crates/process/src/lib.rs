use std::{error::Error, ffi::OsStr, fmt, path::Path, process::Command};

use anyhow::{Context, Result};

/// Runs a program without a shell.
pub struct Run {
    command: Command,
}

/// A program that ran, but failed.
#[derive(Debug)]
pub struct CommandError {
    pub command: String,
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
        Self { command }
    }

    #[must_use]
    pub fn args(mut self, args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Self {
        self.command.args(args);
        self
    }

    /// Returns what it prints. Fails with a [`CommandError`] if the program does.
    pub fn output(mut self) -> Result<String> {
        let name = self.command.get_program().to_string_lossy().into_owned();
        let args = self.command.get_args().map(OsStr::to_string_lossy);
        let command = [name.as_str().into()].into_iter().chain(args).collect::<Vec<_>>().join(" ");
        let output =
            self.command.output().with_context(|| format!("Can't run {name}. Is it installed?"))?;
        let printed = String::from_utf8_lossy(&output.stdout).into_owned();
        if output.status.success() {
            return Ok(printed);
        }
        let errors = String::from_utf8_lossy(&output.stderr);
        let output = CommandError { command, output: printed + &errors };
        Err(output.into())
    }
}
