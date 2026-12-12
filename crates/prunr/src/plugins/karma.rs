//! Karma: the files its configuration (`karma.conf.js` or `.ts`, also in `.config/`, or the one a
//! script starts with `karma start <config>`) serves, relative to its `basePath`, and the packages
//! of its `frameworks` and `plugins` (every `karma-*` package the project declares, without
//! `plugins`). The configuration is a function, so the object it passes to `config.set` is read.

use std::path::Path;

use super::{Context, Contribution, Plugin, names, static_config};

pub struct Karma;

const CONFIGS: &[&str] = &[
    "karma.conf.js",
    "karma.conf.ts",
    ".config/karma.conf.js",
    ".config/karma.conf.ts",
];

impl Plugin for Karma {
    fn name(&self) -> &'static str {
        "karma"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let mut configs: Vec<String> = CONFIGS.iter().map(|name| name.to_string()).collect();
        for arguments in context.arguments("karma") {
            if let [command, config, ..] = arguments.as_slice()
                && command == "start"
                && !config.starts_with('-')
            {
                configs.push(config.trim_start_matches("./").to_string());
            }
        }
        for name in configs {
            let Ok(source) = std::fs::read_to_string(context.root.join(&name)) else {
                continue;
            };
            contribution.read(context.root, &name);
            let config = static_config::set_by_exported_function(&source, Path::new(&name))
                .unwrap_or_default();
            for framework in names(&config["frameworks"]) {
                contribution.reference(match framework {
                    "jasmine" => "jasmine-core",
                    framework => framework,
                });
            }
            if config["plugins"].is_array() {
                for plugin in names(&config["plugins"]) {
                    contribution.reference(plugin);
                }
            } else {
                // Karma loads every `karma-*` package next to it.
                let declared = context.declared.iter();
                let plugins = declared.filter(|package| package.starts_with("karma-"));
                contribution.packages.extend(plugins.cloned());
            }
            let folder = Path::new(&name).parent().unwrap_or(Path::new(""));
            let base = folder.join(config["basePath"].as_str().unwrap_or_default());
            let files = config["files"].as_array().into_iter().flatten();
            for file in files {
                let pattern = file.as_str().or(file["pattern"].as_str());
                if let Some(pattern) = pattern {
                    contribution
                        .tests
                        .push(super::normalize(&base.join(pattern)));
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
    fn the_files_frameworks_and_plugins_the_config_sets_are_read() {
        let dir = project(&[
            (
                "karma.conf.js",
                r#"module.exports = function (config) {
                    config.set({
                        basePath: "web",
                        frameworks: ["jasmine", "mocha"],
                        files: ["karma/**/*.spec.js", { pattern: "karma/fixtures/*.js", included: false }, { watched: false }],
                        plugins: ["karma-jasmine", "./local-plugin.js", { "framework:x": ["factory", f] }],
                    });
                };"#,
            ),
            (
                "e2e/karma.e2e.ts",
                "export default (config) => { config.set({ files: ['a.js'] }); };",
            ),
        ]);
        let manifest = json!({ "scripts": {
            "unit": "karma start",
            "e2e": "karma start ./e2e/karma.e2e.ts --single-run",
            "watch": "karma start --watch",
            "gone": "karma start gone.js"
        } });
        let found = setup(
            dir.path(),
            &declared(&["karma", "karma-chrome-launcher"]),
            &manifest,
        );
        assert_eq!(
            found.tests,
            strings(&[
                "web/karma/**/*.spec.js",
                "web/karma/fixtures/*.js",
                "e2e/a.js"
            ])
        );
        assert_eq!(
            found.packages,
            declared(&[
                "jasmine-core",
                "karma-chrome-launcher",
                "karma-jasmine",
                "mocha"
            ])
        );
        assert_eq!(
            found.files,
            strings(&["./karma.conf.js", "./local-plugin.js", "./e2e/karma.e2e.ts"])
        );
    }
}
