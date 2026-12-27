use std::cmp::Ordering;

use anyhow::{Context, Result};
use polymo_release::{Bump, VersionScheme};

/// <https://peps.python.org/pep-0440/>, without pre-releases and other suffixes. Python versions can
/// have any number of parts, where `1.0` and `1.0.0` are the same.
pub struct PythonVersions;

fn parse(version: &str) -> Option<Vec<u64>> {
    let mut parts = version.split('.').map(|part| part.parse().ok()).collect::<Option<Vec<_>>>()?;
    parts.resize(parts.len().max(3), 0);
    Some(parts)
}

impl VersionScheme for PythonVersions {
    fn next(&self, version: &str, bump: Bump) -> Result<String> {
        let parts = parse(version).with_context(|| format!("{version} has a suffix"))?;
        let (major, minor, patch) = (parts[0], parts[1], parts[2]);
        Ok(match bump {
            Bump::Major => format!("{}.0.0", major + 1),
            Bump::Minor => format!("{major}.{}.0", minor + 1),
            Bump::Patch => format!("{major}.{minor}.{}", patch + 1),
        })
    }

    fn compare(&self, a: &str, b: &str) -> Ordering {
        parse(a).cmp(&parse(b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn increases_versions() {
        assert_eq!(PythonVersions.next("1.0", Bump::Patch).unwrap(), "1.0.1");
        assert_eq!(PythonVersions.next("2026.12.1", Bump::Minor).unwrap(), "2026.13.0");
        assert!(PythonVersions.next("1.0rc1", Bump::Patch).is_err());
        assert!(PythonVersions.compare("1.0", "1.0.0").is_eq());
        assert!(PythonVersions.compare("1.10", "1.9").is_gt());
    }
}
