use std::{error::Error, fmt};

use polymo_workspace::Project;
use serde::{Deserialize, Serialize};

/// How big a change is for the users, from smallest to biggest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Bump {
    Patch,
    Minor,
    Major,
}

impl Bump {
    pub fn name(self) -> &'static str {
        match self {
            Self::Patch => "patch",
            Self::Minor => "minor",
            Self::Major => "major",
        }
    }

    /// Reads a type in a note, where `none` means that nobody will notice the change.
    pub fn parse(name: &str) -> Option<Option<Self>> {
        match name {
            "none" => Some(None),
            "patch" => Some(Some(Self::Patch)),
            "minor" => Some(Some(Self::Minor)),
            "major" => Some(Some(Self::Major)),
            _ => None,
        }
    }
}

/// A file that says what a pull request changes, and for whom.
#[derive(Debug, Clone)]
pub struct Note<'a> {
    /// Relative to the root of the repo.
    pub file: String,
    pub changes: Vec<Change<'a>>,
    /// Empty when nobody will notice the change.
    pub text: String,
}

#[derive(Debug, Clone, Copy)]
pub struct Change<'a> {
    pub project: &'a Project,
    /// `None` when nobody will notice the change in this project.
    pub bump: Option<Bump>,
}

/// A project that gets, or got, a new version.
#[derive(Debug, Clone)]
pub struct Release<'a> {
    pub project: &'a Project,
    pub bump: Bump,
    pub version: String,
    pub tag: String,
    /// The texts of the notes that list this project.
    pub texts: Vec<Text>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Text {
    pub bump: Bump,
    pub text: String,
}

/// Something that people have to fix, unlike a bug or a program that fails.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    pub message: String,
    /// What to do about it.
    #[serde(default)]
    pub help: String,
}

impl Problem {
    pub fn new(message: impl Into<String>, help: impl Into<String>) -> Self {
        Self { message: message.into(), help: help.into() }
    }
}

#[derive(Debug)]
pub struct Problems(pub Vec<Problem>);

impl fmt::Display for Problems {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        for (index, Problem { message, help }) in self.0.iter().enumerate() {
            let line = if index > 0 { "\n" } else { "" };
            write!(formatter, "{line}{}", format!("{message} {help}").trim_end())?;
        }
        Ok(())
    }
}

impl Error for Problems {}

impl Problems {
    pub fn check(problems: Vec<Problem>) -> Result<(), Self> {
        if problems.is_empty() { Ok(()) } else { Err(Self(problems)) }
    }
}
