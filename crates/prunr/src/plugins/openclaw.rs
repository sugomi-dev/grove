//! OpenClaw: a plugin declares in the `openclaw` key of its `package.json` the files OpenClaw
//! loads (`extensions`, `setupEntry`, `providerCatalogEntry`, the specifiers of its `channel`...),
//! the folders of its hooks (each a `handler` or `index`), its static assets and the commands
//! that build them. `openclaw.plugin.json` can name provider catalogs too. The files are
//! production entries. No package enables it: the `openclaw` key does.

use serde_json::Value;

use super::{Context, Contribution, Plugin, names, source_file};

pub struct OpenClaw;

/// The keys whose values are files OpenClaw loads.
const ENTRIES: &[&str] = &[
    "/extensions",
    "/runtimeExtensions",
    "/setupEntry",
    "/runtimeSetupEntry",
    "/providerCatalogEntry",
    "/channel/configuredState/specifier",
    "/channel/persistedAuthState/specifier",
];

impl Plugin for OpenClaw {
    fn name(&self) -> &'static str {
        "openclaw"
    }

    fn enabled(&self, context: &Context) -> bool {
        !context.manifest["openclaw"].is_null()
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let config = &context.manifest["openclaw"];
        let mut entries: Vec<&str> = ENTRIES
            .iter()
            .filter_map(|pointer| config.pointer(pointer))
            .flat_map(names)
            .collect();
        let source = std::fs::read_to_string(context.root.join("openclaw.plugin.json"));
        let plugin: Value = serde_json::from_str(&source.unwrap_or_default()).unwrap_or_default();
        entries.extend(values(&plugin, "providerCatalogEntry"));
        for entry in entries {
            contribution
                .production
                .extend(source_file(context.root, entry));
        }
        for hook in names(&config["hooks"]) {
            let folder = hook.trim_start_matches("./").trim_end_matches('/');
            contribution
                .production
                .push(format!("{folder}/{{handler,index}}.{{ts,js}}"));
        }
        let assets = config["build"]["staticAssets"]
            .as_array()
            .into_iter()
            .flatten();
        for source in assets.filter_map(|asset| asset["source"].as_str()) {
            contribution
                .production
                .push(source.trim_start_matches("./").to_string());
        }
        for key in ["build", "copy"] {
            let command = config["assetScripts"][key].as_str();
            contribution.scripts.extend(command.map(str::to_string));
        }
    }
}

/// The strings `key` holds in a value, at any depth.
fn values<'a>(value: &'a Value, key: &str) -> Vec<&'a str> {
    match value {
        Value::Object(object) => object
            .iter()
            .flat_map(|(name, value)| match (name == key, value) {
                (true, Value::String(text)) => vec![text.as_str()],
                _ => values(value, key),
            })
            .collect(),
        Value::Array(items) => items.iter().flat_map(|item| values(item, key)).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_files_its_manifest_and_plugin_name_are_entries() {
        let dir = project(&[
            (
                "openclaw.plugin.json",
                r#"{ "providers": [{ "providerCatalogEntry": "./dist/catalog.js" }, { "providerCatalogEntry": 1 }] }"#,
            ),
            ("src/index.ts", ""),
            ("src/setup.ts", ""),
            ("src/channel.ts", ""),
            ("src/catalog.ts", ""),
        ]);
        let manifest = json!({
            "openclaw": {
                "extensions": ["./src/index.ts", "./gone.ts"],
                "setupEntry": "./src/setup.ts",
                "channel": { "configuredState": { "specifier": "./src/channel.ts" } },
                "hooks": ["./hooks/start/", "hooks/stop"],
                "build": { "staticAssets": [{ "source": "./assets/**" }, {}] },
                "assetScripts": { "build": "node scripts/assets.js" }
            }
        });
        let found = setup(dir.path(), &declared(&[]), &manifest);
        assert_eq!(
            found.production,
            strings(&[
                "src/index.ts",
                "src/setup.ts",
                "src/channel.ts",
                "src/catalog.ts",
                "hooks/start/{handler,index}.{ts,js}",
                "hooks/stop/{handler,index}.{ts,js}",
                "assets/**",
            ])
        );
        assert_eq!(found.scripts, strings(&["node scripts/assets.js"]));
        let found = setup(dir.path(), &declared(&[]), &json!({}));
        assert_eq!(found, Default::default());
    }
}
