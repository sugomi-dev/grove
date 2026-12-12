//! GraphQL Code Generator: its configuration (`codegen.*`, `.codegenrc.*`, the `codegen` key of
//! `package.json`, or the one a script passes with `--config`) names the plugins and presets it
//! loads by a short name (`typescript` is `@graphql-codegen/typescript`, the `client` preset is
//! `@graphql-codegen/client-preset`), the modules it `require`s first, and the commands of its
//! `hooks`, read like scripts. A configuration in JavaScript or TypeScript is tool code.

use serde_json::Value;

use super::tools::yaml_values;
use super::{Context, Contribution, Plugin, names};

pub struct GraphqlCodegen;

/// Where the configuration can be, in the order the CLI looks.
const CONFIGS: &[&str] = &[
    "codegen.ts",
    "codegen.mts",
    "codegen.cts",
    "codegen.js",
    "codegen.mjs",
    "codegen.cjs",
    "codegen.json",
    "codegen.yml",
    "codegen.yaml",
    ".codegenrc.ts",
    ".codegenrc.js",
    ".codegenrc.json",
    ".codegenrc.yml",
    ".codegenrc.yaml",
];

/// The lifecycle hooks, whose values are commands.
const HOOKS: &[&str] = &[
    "onWatchTriggered",
    "onError",
    "afterStart",
    "beforeDone",
    "beforeOneFileWrite",
    "afterOneFileWrite",
    "beforeAllFileWrite",
    "afterAllFileWrite",
];

/// What a configuration names: plugins, presets, modules it requires, and hook commands.
#[derive(Default)]
struct Named {
    plugins: Vec<String>,
    presets: Vec<String>,
    requires: Vec<String>,
    hooks: Vec<String>,
}

impl Plugin for GraphqlCodegen {
    fn name(&self) -> &'static str {
        "@graphql-codegen/cli"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let mut found = Vec::new();
        if !context.manifest["codegen"].is_null() {
            found.push(from_value(&context.manifest["codegen"]));
        }
        let config = CONFIGS
            .iter()
            .find(|name| context.root.join(name).is_file())
            .map(|name| name.to_string());
        let passed = context.configs_passed_to("graphql-codegen");
        for name in config.into_iter().chain(passed) {
            let name = name.trim_start_matches("./").to_string();
            if name.ends_with(".yml") || name.ends_with(".yaml") {
                found.extend(
                    std::fs::read_to_string(context.root.join(&name))
                        .ok()
                        .map(|source| from_yaml(&source)),
                );
            } else {
                found.extend(
                    contribution
                        .read(context.root, &name)
                        .map(|config| from_value(&config)),
                );
            }
        }
        if found.is_empty() {
            return;
        }
        contribution.packages.insert(self.name().into());
        for named in found {
            for plugin in &named.plugins {
                if plugin.starts_with(['.', '/']) {
                    contribution.reference(plugin);
                } else {
                    contribution.packages.insert(expand(plugin, false, context));
                }
            }
            for preset in &named.presets {
                contribution.packages.insert(expand(preset, true, context));
            }
            for module in &named.requires {
                contribution.reference(module);
            }
            contribution.scripts.extend(named.hooks);
        }
    }
}

/// What a YAML configuration names.
fn from_yaml(source: &str) -> Named {
    Named {
        plugins: yaml_values(source, &["plugins"]),
        presets: yaml_values(source, &["preset"]),
        requires: yaml_values(source, &["require"]),
        hooks: yaml_values(source, HOOKS),
    }
}

/// What a configuration read as JSON names, at any depth.
fn from_value(config: &Value) -> Named {
    let mut named = Named::default();
    let strings = |values: Vec<&Value>| -> Vec<String> {
        values
            .into_iter()
            .flat_map(|value| names(value).into_iter().map(String::from))
            .collect()
    };
    named.plugins = strings(at(config, "plugins"))
        .into_iter()
        .chain(plugin_objects(config))
        .collect();
    named.presets = strings(at(config, "preset"));
    named.requires = strings(at(config, "require"));
    named.hooks = at(config, "hooks")
        .into_iter()
        .flat_map(|hooks| HOOKS.iter().flat_map(|hook| names(&hooks[*hook])))
        .map(String::from)
        .collect();
    named
}

/// The plugins given as `{ name: options }` objects in a list of plugins.
fn plugin_objects(config: &Value) -> Vec<String> {
    at(config, "plugins")
        .into_iter()
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(Value::as_object)
        .flat_map(|object| object.keys().cloned())
        .collect()
}

/// The values of `key` at any depth of a configuration.
fn at<'v>(config: &'v Value, key: &str) -> Vec<&'v Value> {
    match config {
        Value::Object(object) => object
            .iter()
            .flat_map(|(name, value)| match name == key {
                true => vec![value],
                false => at(value, key),
            })
            .collect(),
        Value::Array(items) => items.iter().flat_map(|item| at(item, key)).collect(),
        _ => Vec::new(),
    }
}

/// The package a plugin or preset name stands for: the first expansion the project declares,
/// else the CLI's own (`typescript` is `@graphql-codegen/typescript`, the preset `client` is
/// `@graphql-codegen/client-preset`). A scoped name is the package itself.
fn expand(name: &str, preset: bool, context: &Context) -> String {
    let package = sugomi_core::resolve::package_name(name).to_string();
    if name.starts_with('@') {
        return package;
    }
    let candidates = match preset {
        true => vec![
            format!("@graphql-codegen/{package}-preset"),
            format!("@graphql-codegen/{package}"),
            package,
        ],
        false => vec![
            format!("@graphql-codegen/{package}"),
            format!("graphql-codegen-{package}"),
            package,
        ],
    };
    candidates
        .iter()
        .find(|candidate| context.declared.contains(*candidate))
        .unwrap_or(&candidates[0])
        .clone()
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn plugins_presets_requires_and_hooks_of_a_yaml_config_are_read() {
        let dir = project(&[(
            "codegen.yml",
            "schema: schema.graphql\nrequire:\n  - ts-node/register\ngenerates:\n  src/gql/:\n    \
             preset: client\n    plugins: []\n  src/types.ts:\n    plugins:\n      - typescript\n      \
             - add:\n          content: '// generated'\n      - ./local-plugin.js\n  src/ops.ts:\n    \
             preset: near-operation-file\n    plugins: [typescript-operations]\nhooks:\n  \
             afterAllFileWrite: prettier --write\n",
        )]);
        let packages = declared(&[
            "@graphql-codegen/cli",
            "@graphql-codegen/near-operation-file-preset",
        ]);
        let found = setup(dir.path(), &packages, &json!({}));
        assert_eq!(
            found.packages,
            declared(&[
                "@graphql-codegen/add",
                "@graphql-codegen/cli",
                "@graphql-codegen/client-preset",
                "@graphql-codegen/near-operation-file-preset",
                "@graphql-codegen/typescript",
                "@graphql-codegen/typescript-operations",
                "ts-node",
            ])
        );
        assert_eq!(found.files, strings(&["./local-plugin.js"]));
        assert_eq!(found.scripts, strings(&["prettier --write"]));
    }

    #[test]
    fn a_typescript_config_and_one_a_script_passes_are_read() {
        let dir = project(&[
            (
                "codegen.ts",
                r#"import type { CodegenConfig } from "@graphql-codegen/cli";
                   const config: CodegenConfig = {
                       generates: { "src/": { preset: "client", plugins: ["@custom/plugin", { time: {} }] } },
                       hooks: { afterOneFileWrite: ["eslint --fix"] }
                   };
                   export default config;"#,
            ),
            (
                "other.json",
                r#"{ "generates": { "a.ts": { "plugins": ["typescript"] } } }"#,
            ),
        ]);
        let manifest = json!({
            "scripts": { "gen": "graphql-codegen --config other.json" },
            "codegen": { "require": "dotenv/config" }
        });
        let found = setup(dir.path(), &declared(&["@graphql-codegen/cli"]), &manifest);
        assert_eq!(
            found.packages,
            declared(&[
                "@custom/plugin",
                "@graphql-codegen/cli",
                "@graphql-codegen/client-preset",
                "@graphql-codegen/time",
                "@graphql-codegen/typescript",
                "dotenv",
            ])
        );
        assert_eq!(found.files, strings(&["./codegen.ts", "./other.json"]));
        assert_eq!(found.scripts, strings(&["eslint --fix"]));
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["@graphql-codegen/cli"]), &json!({}));
        assert_eq!(found, Default::default());
    }
}
