use std::path::Path;

use anyhow::Result;
use polymo_release::ValidationIssue;
use polymo_support::Run;
use polymo_workspace::{ProjectId, Version};
use relative_path::RelativePath;

const FIRST_VERSION: &str = "0.0.0";

/// Splits `example.com/greeting/v2` into its base and major version, which is 1 without a suffix.
pub fn split_major(path: &str) -> (&str, u64) {
    let suffix = path.rsplit_once("/v").or_else(|| path.strip_prefix('v').map(|major| ("", major)));
    match suffix.and_then(|(base, major)| Some((base, major.parse().ok()?))) {
        Some((base, major)) if major > 1 => (base, major),
        _ => (path, 1),
    }
}

/// What Go expects before the version in a tag, like `packages/greeting/v`. A module in a folder
/// like `greeting/v2` is tagged without that last part.
pub fn tag_prefix(folder: &RelativePath) -> String {
    match split_major(folder.as_str()).0 {
        "." | "" => "v".into(),
        folder => format!("{folder}/v"),
    }
}

/// Go only has versions in tags. A module without any starts at 0.0.0.
pub fn read_version(root: &Path, folder: &RelativePath) -> Result<Version> {
    let prefix = tag_prefix(folder);
    let git = |args: &[&str]| Run::new("git", root).args(args).output();

    let tags = git(&["tag", "--list", &format!("{prefix}*")])?;
    if let Some(version) = find_latest(&prefix, tags.lines()) {
        return Ok(version);
    }
    // CI often leaves out tags, and starting over at 0.0.0 would release an old version again
    if git(&["rev-parse", "--is-shallow-repository"])?.trim() == "false" {
        return Ok(FIRST_VERSION.into());
    }
    let refs = git(&["ls-remote", "--tags", "--refs", "origin", &format!("refs/tags/{prefix}*")])?;
    let tags = refs.lines().filter_map(|line| line.split_once("refs/tags/")).map(|(_, tag)| tag);
    Ok(find_latest(&prefix, tags).unwrap_or_else(|| FIRST_VERSION.into()))
}

/// Go ignores other tags too, like `v1`.
fn find_latest<'a>(prefix: &str, tags: impl Iterator<Item = &'a str>) -> Option<Version> {
    let versions = tags.filter_map(|tag| tag.strip_prefix(prefix)?.parse::<semver::Version>().ok());
    versions.max().map(|version| version.to_string().into())
}

/// Go only finds version 2 and up if the module is named after it.
pub fn validate_module(id: &ProjectId, module: &str, version: &Version) -> Option<ValidationIssue> {
    let (base, current) = split_major(module);
    let major = version.as_str().split('.').next()?.parse().ok()?;
    if u64::max(major, 1) == current {
        return None;
    }
    let expected = if major < 2 { base.into() } else { format!("{base}/v{major}") };
    let message = format!(
        "{id} would get version {version}, but Go only finds that one if the module is called {expected}. It's called {module}.",
    );
    let help = "Rename it in go.mod and in every import, or use another type in the note.";
    Some(ValidationIssue::new(message).with_help(help))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_tags_that_go_expects() {
        assert_eq!(tag_prefix(".".as_ref()), "v");
        assert_eq!(tag_prefix("packages/greeting".as_ref()), "packages/greeting/v");
        assert_eq!(tag_prefix("packages/greeting/v2".as_ref()), "packages/greeting/v");
        assert_eq!(tag_prefix("packages/video".as_ref()), "packages/video/v");
    }

    #[test]
    fn finds_the_latest_version() {
        let tags = ["a/v1.9.0", "a/v1.10.0", "a/v2", "a/vendor", "b/v3.0.0"];
        assert_eq!(find_latest("a/v", tags.into_iter()).unwrap(), "1.10.0".into());
    }

    #[test]
    fn needs_a_suffix_from_version_2() {
        let id = ProjectId::new("go".into(), "a".into());
        assert_eq!(validate_module(&id, "example.com/a", &"1.1.0".into()), None);
        assert_eq!(validate_module(&id, "example.com/a/v2", &"2.0.0".into()), None);
        let issue = validate_module(&id, "example.com/a", &"2.0.0".into()).unwrap();
        assert!(issue.message.contains("called example.com/a/v2."));
    }
}
