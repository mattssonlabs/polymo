//! Runs tasks with `sh`, like someone who copies them from the documentation.

use std::{
    io::{BufRead, BufReader, Read},
    process::{Command, Stdio},
    thread,
};

use anyhow::{Context, Result};
use polymo_run::{Runner, Step};

pub struct Shell;

impl Runner for Shell {
    fn run(&self, step: &Step, args: &[String], print: &(dyn Fn(&str) + Sync)) -> Result<bool> {
        let Some(script) = &step.task.script else { return Ok(true) };
        let mut child = Command::new("sh")
            // Stops at the first line that fails. What comes after the script is `$0` and `$@`
            .args(["-e", "-c", script, "sh"])
            .args(args)
            .current_dir(&step.folder)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("Can't run sh")?;
        let print_all = |output: &mut dyn Read| {
            for line in BufReader::new(output).split(b'\n').map_while(Result::ok) {
                print(&String::from_utf8_lossy(&line));
            }
        };
        let (mut output, mut errors) =
            (child.stdout.take().expect("it's piped"), child.stderr.take().expect("it's piped"));
        thread::scope(|scope| {
            scope.spawn(|| print_all(&mut output));
            print_all(&mut errors);
        });
        Ok(child.wait()?.success())
    }
}
