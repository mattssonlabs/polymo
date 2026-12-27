use std::cmp::Ordering;

use anyhow::{Result, bail};
use polymo_workspace::Version;
use semver::Prerelease;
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

/// How an ecosystem writes and counts versions.
pub trait VersionScheme {
    /// Fails when the version can't be increased.
    fn next(&self, version: &Version, bump: Bump) -> Result<Version>;

    /// Versions that can't be read come first.
    fn compare(&self, a: &Version, b: &Version) -> Ordering;
}

/// <https://semver.org>
pub struct SemanticVersions;

impl VersionScheme for SemanticVersions {
    fn next(&self, version: &Version, bump: Bump) -> Result<Version> {
        let current = semver::Version::parse(version.as_str())?;
        let semver::Version { major, minor, patch, .. } = current;
        // 2.0.0-beta.1 comes before 2.0.0, so the next major after it is 2.0.0 and not 3.0.0
        let is_prerelease = !current.pre.is_empty();
        let next = match bump {
            Bump::Major if is_prerelease && minor == 0 && patch == 0 => {
                semver::Version::new(major, 0, 0)
            }
            Bump::Major => semver::Version::new(major + 1, 0, 0),
            Bump::Minor if is_prerelease && patch == 0 => semver::Version::new(major, minor, 0),
            Bump::Minor => semver::Version::new(major, minor + 1, 0),
            Bump::Patch if is_prerelease => semver::Version { pre: Prerelease::EMPTY, ..current },
            Bump::Patch => semver::Version::new(major, minor, patch + 1),
        };
        Ok(next.to_string().into())
    }

    fn compare(&self, a: &Version, b: &Version) -> Ordering {
        let parse = |version: &Version| semver::Version::parse(version.as_str()).ok();
        parse(a).cmp(&parse(b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn increases_versions() {
        for (version, bump, expected) in [
            ("0.3.1", Bump::Major, "1.0.0"),
            ("1.2.3", Bump::Minor, "1.3.0"),
            ("1.2.3", Bump::Patch, "1.2.4"),
            ("2.0.0-beta.1", Bump::Major, "2.0.0"),
            ("2.1.0-beta.1", Bump::Major, "3.0.0"),
            ("2.0.0-beta.1", Bump::Patch, "2.0.0"),
        ] {
            assert_eq!(SemanticVersions.next(&version.into(), bump).unwrap(), expected.into());
        }
        assert!(SemanticVersions.next(&"1.0".into(), Bump::Patch).is_err());
    }
}
