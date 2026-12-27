use std::{ffi::OsString, fs, path::Path};

use anyhow::{Result, bail};
use polymo_release::{
    Release,
    interfaces::{Target, TargetContext},
};
use polymo_support::Run;
use polymo_workspace::{Project, Visibility};
use reqwest::{StatusCode, blocking::Client, header::ACCEPT};
use serde::Deserialize;

/// PyPI, or another index that follows the same standard.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "kebab-case", default, deny_unknown_fields)]
pub struct Index {
    /// Where packages are installed from.
    pub index_url: String,
    /// Where packages are uploaded to.
    pub publish_url: String,
}

impl Default for Index {
    fn default() -> Self {
        Self {
            index_url: "https://pypi.org/simple".into(),
            publish_url: "https://upload.pypi.org/legacy/".into(),
        }
    }
}

/// <https://packaging.python.org/en/latest/specifications/simple-repository-api/>
#[derive(Deserialize)]
struct Page {
    files: Vec<File>,
}

#[derive(Deserialize)]
struct File {
    filename: String,
}

impl File {
    /// Reads the version from `pydates-1.0.0-py3-none-any.whl` or `pydates-1.0.0.tar.gz`.
    fn version(&self) -> Option<&str> {
        self.filename.split('-').nth(1).map(|part| part.trim_end_matches(".tar.gz"))
    }

    fn is(&self, extension: &str) -> bool {
        self.filename.ends_with(extension)
    }
}

impl Target for Index {
    fn id(&self) -> &'static str {
        "PyPI"
    }

    fn accepts(&self, project: &Project) -> bool {
        project.visibility == Some(Visibility::Public)
    }

    fn has(&self, release: &Release, _context: &TargetContext) -> Result<bool> {
        let url = format!("{}/{}/", self.index_url.trim_end_matches('/'), release.project.name);
        let request = Client::new().get(&url).header(ACCEPT, "application/vnd.pypi.simple.v1+json");
        let response = request.send()?;
        match response.status() {
            StatusCode::OK => {}
            StatusCode::NOT_FOUND => return Ok(false),
            status => bail!("{url} answered {status}"),
        }
        let mut files = response.json::<Page>()?.files;
        files.retain(|file| file.version() == Some(release.version.as_str()));
        // The two files of a version are uploaded one by one, so only one of them can be there
        Ok([".whl", ".tar.gz"].iter().all(|extension| files.iter().any(|file| file.is(extension))))
    }

    fn publish(&self, release: &Release, context: &TargetContext) -> Result<()> {
        let output = tempfile::tempdir()?;
        Run::new("uv", context.root)
            .args(["build", "--package", &release.project.name, "--out-dir"])
            .args([output.path()])
            .output()?;
        Run::new("uv", context.root)
            .args(["publish", "--publish-url", &self.publish_url])
            // Skips a file that's already there from an upload that failed halfway
            .args(["--check-url", &format!("{}/", self.index_url.trim_end_matches('/'))])
            .args(find_packages(output.path())?)
            .output()?;
        Ok(())
    }
}

fn find_packages(folder: &Path) -> Result<Vec<OsString>> {
    let mut packages = vec![];
    for file in fs::read_dir(folder)? {
        let path = file?.path().into_os_string();
        let name = path.to_string_lossy();
        if name.ends_with(".whl") || name.ends_with(".tar.gz") {
            packages.push(path);
        }
    }
    Ok(packages)
}
