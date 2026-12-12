//! WebdriverIO (`@wdio/cli`): the `config` its configuration exports (`wdio.conf.*`, or the one a
//! script runs with `wdio run <config>`): the `specs` and `suites` are test files, relative to the
//! configuration, and its `framework`, `runner`, `reporters` and `services` name packages
//! (`mocha` is `@wdio/mocha-framework`, `chromedriver` can be `wdio-chromedriver-service`).

use std::path::Path;

use serde_json::Value;

use super::{Context, Contribution, Plugin, static_config};

pub struct WebdriverIo;

const CONFIGS: &[&str] = &[
    "wdio.conf.js",
    "wdio.conf.cjs",
    "wdio.conf.mjs",
    "wdio.conf.ts",
    "wdio.conf.cts",
    "wdio.conf.mts",
];

impl Plugin for WebdriverIo {
    fn name(&self) -> &'static str {
        "@wdio/cli"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let mut configs: Vec<String> = CONFIGS.iter().map(|name| name.to_string()).collect();
        for arguments in context.arguments("wdio") {
            let mut words = arguments.iter().filter(|word| !word.starts_with('-'));
            let config = match words.next() {
                Some(run) if run == "run" => words.next(),
                first => first,
            };
            configs.extend(config.map(|path| path.trim_start_matches("./").to_string()));
        }
        for name in configs {
            let Ok(source) = std::fs::read_to_string(context.root.join(&name)) else {
                continue;
            };
            contribution.read(context.root, &name);
            contribution.packages.insert(self.name().into());
            let path = Path::new(&name);
            let config = static_config::exported(&source, path, "config").unwrap_or_default();
            configure(
                context,
                &config,
                path.parent().unwrap_or(Path::new("")),
                contribution,
            );
        }
    }
}

/// What one configuration, in the folder `base`, adds.
fn configure(context: &Context, config: &Value, base: &Path, contribution: &mut Contribution) {
    let suites = config["suites"]
        .as_object()
        .into_iter()
        .flat_map(|s| s.values());
    for spec in std::iter::once(&config["specs"])
        .chain(suites)
        .flat_map(strings)
    {
        let spec = spec.trim_start_matches("file://");
        contribution.tests.push(super::normalize(&base.join(spec)));
    }
    let plugins = [
        (&config["framework"], "framework"),
        (&config["runner"], "runner"),
        (&config["reporters"], "reporter"),
        (&config["services"], "service"),
    ];
    for (option, kind) in plugins {
        let names = match (option, kind) {
            (Value::Null, "runner") => vec!["local"],
            (option, _) => super::names(option),
        };
        for name in names
            .into_iter()
            .filter(|name| !name.starts_with(['/', '.']))
        {
            contribution.packages.insert(package(context, name, kind));
        }
    }
}

/// The package of a plugin: a scoped name is itself; another is `@wdio/<name>-<kind>`, or
/// `wdio-<name>-<kind>` when the project declares that one.
fn package(context: &Context, name: &str, kind: &str) -> String {
    if name.starts_with('@') {
        return name.to_string();
    }
    let name = name.to_lowercase();
    let community = format!("wdio-{name}-{kind}");
    match context.declared.contains(&community) {
        true => community,
        false => format!("@wdio/{name}-{kind}"),
    }
}

/// Every string in a value, at any depth (`specs` can group files in lists).
fn strings(value: &Value) -> Vec<&str> {
    match value {
        Value::String(text) => vec![text.as_str()],
        Value::Array(items) => items.iter().flat_map(strings).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn specs_suites_and_the_plugins_of_the_config_are_read() {
        let dir = project(&[
            (
                "wdio.conf.ts",
                r#"export const config: WebdriverIO.Config = {
                    specs: ["./specs/**/*.ts", ["./specs/group/a.ts", "file://specs/group/b.ts"]],
                    suites: { login: ["./suites/login/*.ts"] },
                    framework: "mocha",
                    reporters: ["spec", ["allure", { outputDir: "out" }], "@company/wdio-reporter", "./local.js", Custom],
                    services: ["chromedriver", ["Sauce", {}]],
                };"#,
            ),
            (
                "e2e/wdio.mobile.js",
                r#"exports.config = { runner: ["browser", {}] };"#,
            ),
        ]);
        let manifest = json!({ "scripts": {
            "e2e": "wdio run ./e2e/wdio.mobile.js --headless",
            "short": "wdio e2e/wdio.mobile.js",
            "config": "wdio",
            "gone": "wdio run gone.js"
        } });
        let found = setup(
            dir.path(),
            &declared(&["@wdio/cli", "wdio-chromedriver-service"]),
            &manifest,
        );
        assert_eq!(
            found.tests,
            strings(&[
                "specs/**/*.ts",
                "specs/group/a.ts",
                "specs/group/b.ts",
                "suites/login/*.ts",
            ])
        );
        assert_eq!(
            found.packages,
            declared(&[
                "@company/wdio-reporter",
                "@wdio/allure-reporter",
                "@wdio/cli",
                "@wdio/browser-runner",
                "@wdio/local-runner",
                "@wdio/mocha-framework",
                "@wdio/sauce-service",
                "@wdio/spec-reporter",
                "wdio-chromedriver-service",
            ])
        );
        assert_eq!(
            found.files,
            strings(&["./wdio.conf.ts", "./e2e/wdio.mobile.js"])
        );
    }
}
