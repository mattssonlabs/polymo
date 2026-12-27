//! Changes TOML files without touching the comments, order and spacing around a change.

use std::{fs, path::Path};

use anyhow::{Context, Result};
use toml_edit::{DocumentMut, Item, Value};

/// Changes a file, and only writes it if that made a difference.
pub fn edit_toml(file: &Path, edit: impl FnOnce(&mut DocumentMut)) -> Result<()> {
    let content =
        fs::read_to_string(file).with_context(|| format!("Can't read {}", file.display()))?;
    let mut document: DocumentMut =
        content.parse().with_context(|| format!("Can't read {}", file.display()))?;
    edit(&mut document);
    let edited = document.to_string();
    if edited != content {
        fs::write(file, edited)?;
    }
    Ok(())
}

/// Replaces a text, if there is one.
pub fn replace_text(item: Option<&mut Item>, text: &str) {
    if let Some(Item::Value(Value::String(value))) = item {
        let decor = value.decor().clone();
        *value = toml_edit::Formatted::new(text.into());
        *value.decor_mut() = decor;
    }
}
