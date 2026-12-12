//! Commitizen: the adapter of its configuration (`.czrc`, `.cz.json` or the `config.commitizen`
//! key of `package.json`) is used: a package (`cz-conventional-changelog`, also written as
//! `./node_modules/cz-conventional-changelog`, the way `commitizen init` writes it) or a file of
//! the project.

use serde_json::Value;

use super::{Context, Contribution, Plugin};

pub struct Commitizen;

impl Plugin for Commitizen {
    fn name(&self) -> &'static str {
        "commitizen"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let mut configs: Vec<Value> = [".czrc", ".cz.json"]
            .iter()
            .filter_map(|name| std::fs::read_to_string(context.root.join(name)).ok())
            .map(|source| serde_json::from_str(&source).unwrap_or_default())
            .collect();
        configs.push(context.manifest["config"]["commitizen"].clone());
        for config in configs.iter().filter(|config| config.is_object()) {
            contribution.packages.insert(self.name().into());
            if let Some(path) = config["path"].as_str() {
                match path.split_once("node_modules/") {
                    Some((_, package)) => contribution.reference(package),
                    None => contribution.reference(path),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_adapter_is_a_package_or_a_file() {
        let dir = project(&[
            (".czrc", r#"{ "path": "cz-emoji" }"#),
            (".cz.json", r#"{ "path": "./tools/adapter.js" }"#),
        ]);
        let manifest = json!({ "config": {
            "commitizen": { "path": "./node_modules/cz-conventional-changelog" }
        } });
        let found = setup(dir.path(), &declared(&["commitizen"]), &manifest);
        assert_eq!(
            found.packages,
            declared(&["commitizen", "cz-conventional-changelog", "cz-emoji"])
        );
        assert_eq!(found.files, strings(&["./tools/adapter.js"]));
        let dir = project(&[(".czrc", "not json")]);
        let found = setup(dir.path(), &declared(&["commitizen"]), &json!({}));
        assert!(found.packages.is_empty());
        let dir = project(&[(".cz.json", r#"{ "maxHeaderWidth": 72 }"#)]);
        let found = setup(dir.path(), &declared(&["commitizen"]), &json!({}));
        assert_eq!(found.packages, declared(&["commitizen"]));
    }
}
