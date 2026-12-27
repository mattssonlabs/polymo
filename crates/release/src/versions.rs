use anyhow::Result;
use polymo_workspace::Version;
use semver::Prerelease;

use crate::Bump;

/// How an ecosystem writes and counts versions.
pub trait VersionScheme {
    /// Fails when the version can't be increased.
    fn next(&self, version: &Version, bump: Bump) -> Result<Version>;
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
