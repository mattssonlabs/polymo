use std::cmp::Ordering;

use anyhow::Result;
use polymo_release::{Bump, VersionScheme, increase};
use polymo_workspace::Version;

/// <https://peps.python.org/pep-0440/>. Python versions can have any number of parts, where `1.0`
/// and `1.0.0` are the same.
pub struct PythonVersions;

pub fn parse(version: &Version) -> Result<pep440_rs::Version> {
    Ok(version.as_str().parse()?)
}

impl VersionScheme for PythonVersions {
    fn next(&self, version: &Version, bump: Bump) -> Result<Version> {
        let current = parse(version)?;
        let part = |index| current.release().get(index).copied().unwrap_or(0);
        let parts = [part(0), part(1), part(2)];
        // The next version can't be the final one of a prerelease with more parts
        let is_prerelease = current.any_prerelease() && current.release().len() <= parts.len();
        let next = increase(parts, is_prerelease, bump);
        Ok(pep440_rs::Version::new(next).with_epoch(current.epoch()).to_string().into())
    }

    fn compare(&self, a: &Version, b: &Version) -> Ordering {
        parse(a).ok().cmp(&parse(b).ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn increases_versions() {
        for (version, bump, expected) in [
            ("1.0", Bump::Patch, "1.0.1"),
            ("2026.12.1", Bump::Minor, "2026.13.0"),
            ("2.0.0rc1", Bump::Major, "2.0.0"),
            ("1.2.3.4rc1", Bump::Patch, "1.2.4"),
            ("1!1.0.post1", Bump::Patch, "1!1.0.1"),
        ] {
            assert_eq!(PythonVersions.next(&version.into(), bump).unwrap(), expected.into());
        }
        assert!(PythonVersions.compare(&"1.0".into(), &"1.0.0".into()).is_eq());
        assert!(PythonVersions.compare(&"1.10".into(), &"1.9".into()).is_gt());
        assert!(PythonVersions.compare(&"1.0rc1".into(), &"1.0".into()).is_lt());
    }
}
