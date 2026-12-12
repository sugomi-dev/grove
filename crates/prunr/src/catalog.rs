//! The catalogs of `pnpm-workspace.yaml`: versions declared once (`catalog:`, and named ones
//! under `catalogs:`) that each `package.json` takes with `"react": "catalog:"` or
//! `"catalog:<name>"`. An entry no `package.json` takes is unused.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

pub const FILE_NAME: &str = "pnpm-workspace.yaml";

/// A package a catalog gives a version, at its line of `pnpm-workspace.yaml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The named catalog it is in; none for the default `catalog:`.
    pub catalog: Option<String>,
    pub package: String,
    pub line: u32,
}

/// The entries of the catalogs of `pnpm-workspace.yaml`, in the block style pnpm writes.
pub fn entries(yaml: &str) -> Vec<Entry> {
    let mut found = Vec::new();
    // The top-level key the lines are under, and in `catalogs:` the indent of the names.
    let (mut section, mut names_indent, mut catalog) = ("", None, None);
    for (index, line) in yaml.lines().enumerate() {
        let text = line.split(" #").next().unwrap_or_default().trim_end();
        let trimmed = text.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = text.len() - trimmed.len();
        let Some((key, value)) = trimmed.split_once(':') else {
            continue;
        };
        let key = key.trim().trim_matches(['"', '\'']).to_string();
        if indent == 0 {
            section = match key.as_str() {
                "catalog" => "catalog",
                "catalogs" => "catalogs",
                _ => "",
            };
            names_indent = None;
            continue;
        }
        let entry = |catalog: Option<String>| Entry {
            catalog,
            package: key.clone(),
            line: index as u32 + 1,
        };
        match section {
            "catalog" => found.push(entry(None)),
            "catalogs" if *names_indent.get_or_insert(indent) == indent => {
                catalog = (value.trim().is_empty()).then(|| key.clone());
            }
            "catalogs" if catalog.is_some() => found.push(entry(catalog.clone())),
            _ => {}
        }
    }
    found
}

/// The catalog entries a `package.json` takes, as `(catalog, package)`.
pub fn references(manifest: &Value) -> BTreeSet<(Option<String>, String)> {
    let fields = [
        "dependencies",
        "devDependencies",
        "optionalDependencies",
        "peerDependencies",
    ];
    let mut found = BTreeSet::new();
    for field in fields {
        let Value::Object(dependencies) = &manifest[field] else {
            continue;
        };
        for (package, version) in dependencies {
            let Some(name) = version.as_str().and_then(|v| v.strip_prefix("catalog:")) else {
                continue;
            };
            let catalog = match name.trim() {
                "" | "default" => None,
                name => Some(name.to_string()),
            };
            found.insert((catalog, package.clone()));
        }
    }
    found
}

/// The entries of the catalogs at `root` that no `package.json` of the packages in `dirs`
/// takes.
pub fn unused(root: &Path, dirs: &[String]) -> Vec<Entry> {
    let Ok(yaml) = std::fs::read_to_string(root.join(FILE_NAME)) else {
        return Vec::new();
    };
    let taken: BTreeSet<(Option<String>, String)> = dirs
        .iter()
        .filter_map(|dir| std::fs::read_to_string(root.join(dir).join("package.json")).ok())
        .filter_map(|text| serde_json::from_str::<Value>(&text).ok())
        .flat_map(|manifest| references(&manifest))
        .collect();
    entries(&yaml)
        .into_iter()
        .filter(|entry| !taken.contains(&(entry.catalog.clone(), entry.package.clone())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn entry(catalog: Option<&str>, package: &str, line: u32) -> Entry {
        Entry {
            catalog: catalog.map(str::to_string),
            package: package.to_string(),
            line,
        }
    }

    #[test]
    fn the_default_and_named_catalogs_are_read_with_their_lines() {
        let yaml = "packages:\n  - 'packages/*'\n\ncatalog:\n  react: ^19 # pinned\n  \
                    \"@types/node\": ^22\n  # a comment\n\ncatalogs:\n  legacy:\n    \
                    react: ^17\n  stray: 1\n    ignored: 1\n  next:\n    react: ^20\n\
                    onlyBuiltDependencies:\n  - esbuild\n  no-colon\n";
        assert_eq!(
            entries(yaml),
            [
                entry(None, "react", 5),
                entry(None, "@types/node", 6),
                entry(Some("legacy"), "react", 11),
                entry(Some("next"), "react", 15),
            ]
        );
    }

    #[test]
    fn a_package_json_takes_entries_with_the_catalog_protocol() {
        let manifest = json!({
            "dependencies": { "react": "catalog:", "a": "^1", "b": 2 },
            "devDependencies": { "vitest": "catalog:default", "jest": "catalog:legacy" },
            "peerDependencies": "nope"
        });
        assert_eq!(
            references(&manifest),
            BTreeSet::from([
                (None, "react".to_string()),
                (None, "vitest".to_string()),
                (Some("legacy".to_string()), "jest".to_string()),
            ])
        );
    }

    #[test]
    fn without_a_workspace_file_there_is_no_catalog() {
        let dir = tempfile::tempdir().unwrap();
        assert!(unused(dir.path(), &[String::new()]).is_empty());
    }
}
