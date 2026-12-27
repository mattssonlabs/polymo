use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use anyhow::Result;
use polymo_support::Run;
use polymo_workspace::Project;
use serde::Deserialize;

use crate::versions::{read_version, split_major};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Work {
    #[serde(default)]
    r#use: Option<Vec<Use>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Use {
    disk_path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Mod {
    module: Module,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Module {
    path: String,
}

/// The full name of a module, like `github.com/example/demo/packages/greeting`.
pub fn read_path(folder: &Path) -> Result<String> {
    let output = Run::new("go", folder).args(["mod", "edit", "-json"]).output()?;
    Ok(serde_json::from_str::<Mod>(&output)?.module.path)
}

/// Finds the modules in go.work, or the one in the root.
pub fn find_projects(root: &Path, published: &[String]) -> Result<Vec<Project>> {
    let mut folders = vec![];
    if root.join("go.work").exists() {
        let output = Run::new("go", root).args(["work", "edit", "-json"]).output()?;
        for Use { disk_path } in serde_json::from_str::<Work>(&output)?.r#use.unwrap_or_default() {
            let path = disk_path.trim_start_matches("./").trim_end_matches('/');
            folders.push(if path.is_empty() { ".".into() } else { path.to_string() });
        }
    } else if root.join("go.mod").exists() {
        folders.push(".".into());
    }

    let mut modules = vec![];
    for folder in folders {
        modules.push((read_path(&root.join(&folder))?, folder));
    }
    let get_short_name = |module: &str| {
        let (module, _) = split_major(module);
        module.rsplit('/').next().unwrap_or(module).to_string()
    };
    let names: BTreeMap<_, _> = modules
        .iter()
        .map(|(module, folder)| {
            let name = get_short_name(module);
            let same = modules.iter().filter(|(other, _)| get_short_name(other) == name);
            (module.clone(), if same.count() > 1 { folder.clone() } else { name })
        })
        .collect();
    modules
        .iter()
        .map(|(module, path)| {
            let used = find_used_modules(&root.join(path))?;
            Ok(Project {
                path: path.clone(),
                ecosystem: String::new(),
                name: names[module].clone(),
                version: Some(read_version(root, path)?),
                published: Some(published.contains(path)),
                uses: used
                    .iter()
                    .filter(|used| *used != module)
                    .filter_map(|used| names.get(used).cloned())
                    .collect(),
            })
        })
        .collect()
}

/// With go.work, a module doesn't have to list the ones it uses. So this looks at its imports.
fn find_used_modules(folder: &Path) -> Result<BTreeSet<String>> {
    let format = "{{with .Module}}{{.Path}}{{end}}";
    let output = Run::new("go", folder)
        .args(["list", "-e", "-deps", "-f", format, "./..."])
        // External modules don't matter here, so they don't have to be downloaded
        .env("GOPROXY", "off")
        .env("GOFLAGS", "-mod=readonly")
        .output()?;
    Ok(output.lines().filter(|line| !line.is_empty()).map(Into::into).collect())
}
