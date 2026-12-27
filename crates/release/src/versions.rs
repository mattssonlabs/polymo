use std::cmp::Ordering;

use anyhow::Result;
use semver::{Prerelease, Version};

use crate::Bump;

/// How an ecosystem writes and counts versions.
pub trait VersionScheme {
    /// Fails when the version can't be increased.
    fn next(&self, version: &str, bump: Bump) -> Result<String>;

    /// Versions that can't be read come first.
    fn compare(&self, a: &str, b: &str) -> Ordering;
}

/// <https://semver.org>, which npm, Cargo and Go follow.
pub struct SemanticVersions;

impl VersionScheme for SemanticVersions {
    fn next(&self, version: &str, bump: Bump) -> Result<String> {
        let current = Version::parse(version)?;
        let Version { major, minor, patch, .. } = current;
        // 2.0.0-beta.1 is a step towards 2.0.0, so the smaller parts don't increase again
        let is_step = |bump| !current.pre.is_empty() && bump;
        let next = match bump {
            Bump::Major if is_step(minor == 0 && patch == 0) => Version::new(major, 0, 0),
            Bump::Major => Version::new(major + 1, 0, 0),
            Bump::Minor if is_step(patch == 0) => Version::new(major, minor, 0),
            Bump::Minor => Version::new(major, minor + 1, 0),
            Bump::Patch if is_step(true) => Version { pre: Prerelease::EMPTY, ..current },
            Bump::Patch => Version::new(major, minor, patch + 1),
        };
        Ok(next.to_string())
    }

    fn compare(&self, a: &str, b: &str) -> Ordering {
        Version::parse(a).ok().cmp(&Version::parse(b).ok())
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
            assert_eq!(SemanticVersions.next(version, bump).unwrap(), expected);
        }
        assert!(SemanticVersions.next("1.0", Bump::Patch).is_err());
    }
}
