use anyhow::{Result, bail};
use polymo_workspace::{Project, Version};
use relative_path::RelativePathBuf;

/// How big a change is for the users, from smallest to biggest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
    pub fn parse(name: &str) -> Result<Option<Self>> {
        match name {
            "none" => Ok(None),
            "patch" => Ok(Some(Self::Patch)),
            "minor" => Ok(Some(Self::Minor)),
            "major" => Ok(Some(Self::Major)),
            _ => bail!("{name} should be major, minor, patch or none."),
        }
    }
}

/// A file that says what a pull request changes, and for whom.
#[derive(Debug, Clone)]
pub struct Note<'a> {
    /// From the root of the repo.
    pub file: RelativePathBuf,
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
    pub version: Version,
    pub tag: String,
    /// The texts of the notes that list this project.
    pub texts: Vec<Text>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    pub bump: Bump,
    pub text: String,
}

/// Something that people have to fix, unlike a bug or a program that fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub message: String,
    /// What to do about it.
    pub help: String,
}

impl Problem {
    pub fn new(message: impl Into<String>, help: impl Into<String>) -> Self {
        Self { message: message.into(), help: help.into() }
    }
}
