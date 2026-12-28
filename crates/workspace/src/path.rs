use std::path::Path;

use anyhow::Result;
use relative_path::RelativePathBuf;

/// `.` for the root itself. Fails for a folder outside it.
pub fn get_relative_path(root: &Path, folder: &Path) -> Result<RelativePathBuf> {
    let path = RelativePathBuf::from_path(folder.strip_prefix(root)?)?;
    Ok(if path.as_str().is_empty() { ".".into() } else { path })
}
