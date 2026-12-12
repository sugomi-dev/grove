//! unbuild: the `entries` of `build.config.*`, a path (`./src/index`) or a builder's `input`
//! (mkdist's `./src/runtime/`, a folder), are the sources of the package's build.

use super::{Context, Contribution, Plugin, tools};

pub struct Unbuild;

impl Plugin for Unbuild {
    fn name(&self) -> &'static str {
        "unbuild"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let Some(config) = contribution.config_file(context.root, &["build.config"]) else {
            return;
        };
        contribution.packages.insert(self.name().to_string());
        // One config, or a list of them.
        let single = std::slice::from_ref(&config);
        let configs = config.as_array().map_or(single, Vec::as_slice);
        let entries = configs
            .iter()
            .filter_map(|config| config["entries"].as_array())
            .flatten()
            .filter_map(|entry| entry.as_str().or(entry["input"].as_str()));
        contribution
            .production
            .extend(entries.flat_map(tools::entry));
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn entries_and_builder_inputs_of_each_config_are_production_entries() {
        let dir = project(&[(
            "build.config.json",
            r#"[{ "entries": ["./src/index", { "builder": "mkdist", "input": "./src/runtime/" }, { "builder": "rollup" }] }, { "name": "other" }]"#,
        )]);
        let found = setup(dir.path(), &declared(&["unbuild"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&["src/index", "src/index.*", "src/runtime/**"])
        );
        assert!(found.packages.contains("unbuild"));
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["unbuild"]), &json!({}));
        assert!(found.packages.is_empty());
    }
}
