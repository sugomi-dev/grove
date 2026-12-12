//! nyc: the packages of the `extends` and `require` of its configuration (`.nycrc`, `.nycrc.json`,
//! `.yml`, `.yaml`, `nyc.config.js`, `.cjs`, `.mjs` or the `nyc` key of `package.json`), and the
//! command it runs with coverage (`nyc mocha`), read like a script.

use super::tools::{BASE, Tool, key};
use super::{Context, Contribution, Plugin};

pub struct Nyc;

const CONFIG: Tool = Tool {
    name: "nyc",
    configs: &[
        ".nycrc",
        ".nycrc.json",
        ".nycrc.yml",
        ".nycrc.yaml",
        "nyc.config.js",
        "nyc.config.cjs",
        "nyc.config.mjs",
    ],
    manifest_key: "nyc",
    keys: &[key("extends", "", ""), key("require", "", "")],
    ..BASE
};

/// The commands of nyc itself, which run nothing else.
const COMMANDS: &[&str] = &["check-coverage", "instrument", "merge", "report"];

/// The flags of nyc that take no value (also as `--no-x`).
const BOOLEANS: &[&str] = &[
    "all",
    "auto-wrap",
    "babel-cache",
    "cache",
    "check-coverage",
    "clean",
    "compact",
    "complete-copy",
    "delete",
    "eager",
    "es-modules",
    "exclude-after-remap",
    "exclude-node-modules",
    "exit-on-error",
    "hook-require",
    "hook-run-in-context",
    "hook-run-in-this-context",
    "in-place",
    "instrument",
    "per-file",
    "preserve-comments",
    "produce-source-map",
    "show-process-tree",
    "silent",
    "skip-empty",
    "skip-full",
    "source-map",
    "use-spawn-wrap",
    "a",
    "c",
    "s",
];

impl Plugin for Nyc {
    fn name(&self) -> &'static str {
        "nyc"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        CONFIG.contribute(context, contribution);
        for arguments in context.arguments("nyc") {
            contribution.scripts.extend(command(&arguments));
        }
    }
}

/// The command nyc runs, after its own flags: none for its own commands (`nyc report`).
fn command(arguments: &[String]) -> Option<String> {
    let mut at = 0;
    while let Some(word) = arguments.get(at) {
        let Some(flag) = word.strip_prefix("--").or(word.strip_prefix('-')) else {
            break;
        };
        let flag = flag.strip_prefix("no-").unwrap_or(flag);
        at += match flag.contains('=') || BOOLEANS.contains(&flag) {
            true => 1,
            // The flag and its value.
            false => 2,
        };
    }
    let command = arguments.get(at..).unwrap_or_default();
    match command.first() {
        Some(first) if !COMMANDS.contains(&first.as_str()) => Some(command.join(" ")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_config_names_packages_and_the_command_nyc_runs_is_a_script() {
        let dir = project(&[(
            ".nycrc.json",
            r#"{ "extends": "@istanbuljs/nyc-config-typescript", "require": ["ts-node/register"] }"#,
        )]);
        let manifest = json!({ "scripts": {
            "test": "nyc --reporter lcov --reporter=text --silent --no-clean -a mocha --exit",
            "report": "nyc report --reporter html",
            "flags": "nyc --all --reporter",
            "bare": "nyc"
        } });
        let found = setup(dir.path(), &declared(&["nyc"]), &manifest);
        assert_eq!(found.scripts, strings(&["mocha --exit"]));
        assert_eq!(
            found.packages,
            declared(&["@istanbuljs/nyc-config-typescript", "nyc", "ts-node"])
        );
    }
}
