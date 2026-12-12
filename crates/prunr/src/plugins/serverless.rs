//! Serverless Framework: the `handler` of each function (`src/handler.hello`: the file
//! `src/handler`, export `hello`) is a production entry the platform calls, and the `plugins`
//! name packages the CLI loads. The configuration is `serverless.yml` (or `.yaml`, `.json`, or a
//! `serverless.ts`/`.js` read statically).

use serde_json::Value;

use super::tools::yaml_values;
use super::{Context, Contribution, Plugin, names, source_file};

pub struct Serverless;

/// osls, the fork of the Serverless Framework, reads the same configuration.
pub struct Osls;

impl Plugin for Serverless {
    fn name(&self) -> &'static str {
        "serverless"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        framework(self.name(), context, contribution);
    }
}

impl Plugin for Osls {
    fn name(&self) -> &'static str {
        "osls"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        framework(self.name(), context, contribution);
    }
}

/// What the framework (its package is `name`) loads.
fn framework(name: &str, context: &Context, contribution: &mut Contribution) {
    let yaml = ["serverless.yml", "serverless.yaml"]
        .iter()
        .find_map(|name| std::fs::read_to_string(context.root.join(name)).ok());
    let (handlers, plugins) = match yaml {
        Some(source) => (
            yaml_values(&source, &["handler"]),
            yaml_values(&source, &["plugins"]),
        ),
        None => {
            let Some(config) = contribution.config_file(context.root, &["serverless"]) else {
                return;
            };
            let handlers = match &config["functions"] {
                Value::Object(functions) => functions
                    .values()
                    .filter_map(|function| function["handler"].as_str())
                    .map(String::from)
                    .collect(),
                _ => Vec::new(),
            };
            let plugins = names(&config["plugins"]).into_iter().map(String::from);
            (handlers, plugins.collect())
        }
    };
    contribution.packages.insert(name.into());
    for plugin in plugins {
        contribution.reference(&plugin);
    }
    for handler in handlers {
        // `src/handler.hello`: the file, then the function it exports.
        let file = handler
            .rsplit_once('.')
            .map_or(handler.as_str(), |(f, _)| f);
        contribution
            .production
            .extend(source_file(context.root, file));
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn each_function_handler_is_an_entry_and_the_plugins_are_used() {
        let dir = project(&[
            (
                "serverless.yml",
                "service: api\nplugins:\n  - serverless-offline\n  - ./local-plugin\n\
                 functions:\n  hello:\n    handler: functions/hello.handler # greets\n  \
                 bye:\n    handler: 'functions/bye.main'\n  gone:\n    handler: functions/gone.main\n  \
                 custom:\n    handler: ${self:custom.handler}\n",
            ),
            ("functions/hello.js", ""),
            ("functions/bye.ts", ""),
            ("local-plugin.js", ""),
        ]);
        let found = setup(dir.path(), &declared(&["serverless"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&["functions/hello.js", "functions/bye.ts"])
        );
        assert_eq!(
            found.packages,
            declared(&["serverless", "serverless-offline"])
        );
        assert_eq!(found.files, strings(&["./local-plugin"]));
    }

    #[test]
    fn osls_reads_the_same_configuration() {
        let dir = project(&[
            (
                "serverless.yml",
                "functions:\n  a:\n    handler: src/a.main\n",
            ),
            ("src/a.js", ""),
        ]);
        let found = setup(dir.path(), &declared(&["osls"]), &json!({}));
        assert_eq!(found.production, strings(&["src/a.js"]));
        assert_eq!(found.packages, declared(&["osls"]));
    }

    #[test]
    fn a_serverless_ts_is_read_statically_and_without_a_config_nothing() {
        let dir = project(&[
            (
                "serverless.ts",
                r#"const config = {
                    plugins: ["serverless-esbuild"],
                    functions: { a: { handler: "src/a.main" }, b: {} }
                };
                module.exports = config;"#,
            ),
            ("src/a.ts", ""),
        ]);
        let found = setup(dir.path(), &declared(&["serverless"]), &json!({}));
        assert_eq!(found.production, strings(&["src/a.ts"]));
        assert_eq!(
            found.packages,
            declared(&["serverless", "serverless-esbuild"])
        );
        assert_eq!(found.files, strings(&["./serverless.ts"]));
        let dir = project(&[("serverless.json", "{}")]);
        let found = setup(dir.path(), &declared(&["serverless"]), &json!({}));
        assert_eq!(found.packages, declared(&["serverless"]));
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["serverless"]), &json!({}));
        assert_eq!(found, Default::default());
    }
}
