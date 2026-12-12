//! Railway: the commands of its config as code (`railway.json`, `railway.toml`) and of its
//! infrastructure as code (`.railway/railway.ts`, whose services take `build`, `start` and
//! `preDeploy`). They are read like scripts; the file a start command runs is production code.

use super::{Context, Contribution, Plugin, source_file};

pub struct Railway;

const CONFIGS: &[&str] = &["railway.json", "railway.toml", ".railway/railway.ts"];

/// Keys whose commands start the service.
const START: &[&str] = &["startCommand", "start"];
/// Keys whose commands build or prepare it.
const OTHER: &[&str] = &["buildCommand", "build", "preDeployCommand", "preDeploy"];

impl Plugin for Railway {
    fn name(&self) -> &'static str {
        "railway"
    }

    fn enabled(&self, context: &Context) -> bool {
        CONFIGS.iter().any(|name| context.root.join(name).is_file())
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        // The infrastructure as code imports `railway/iac`.
        contribution.module(context.root, ".railway/railway.ts");
        for name in CONFIGS {
            let source = std::fs::read_to_string(context.root.join(name)).unwrap_or_default();
            for (key, command) in commands(&source) {
                if START.contains(&key.as_str()) {
                    let runs = crate::scripts::files(&command);
                    let file = runs.iter().find_map(|run| {
                        let mut candidates = run.candidates.iter();
                        candidates.find_map(|path| source_file(context.root, path))
                    });
                    contribution.production.extend(file);
                }
                contribution.scripts.push(command);
            }
        }
    }
}

/// The commands a configuration gives the keys of Railway's commands, with their key: a string
/// or a list of them, in JSON, TOML or TypeScript.
fn commands(source: &str) -> Vec<(String, String)> {
    let entry = regex::Regex::new(
        r#"["']?(\w+)["']?\s*[:=]\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|`[^`]*`|\[[^\]]*\])"#,
    )
    .expect("the pattern compiles");
    let string = regex::Regex::new(r#""((?:[^"\\]|\\.)*)"|'((?:[^'\\]|\\.)*)'|`([^`]*)`"#)
        .expect("the pattern compiles");
    entry
        .captures_iter(source)
        .filter(|groups| START.contains(&&groups[1]) || OTHER.contains(&&groups[1]))
        .flat_map(|groups| {
            let key = groups[1].to_string();
            let value = groups[2].to_string();
            let strings: Vec<String> = string
                .captures_iter(&value)
                .filter_map(|text| text.get(1).or(text.get(2)).or(text.get(3)))
                .map(|text| text.as_str().to_string())
                .collect();
            strings
                .into_iter()
                .map(move |command| (key.clone(), command))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::commands;
    use serde_json::json;

    #[test]
    fn commands_are_strings_or_lists_under_railway_keys() {
        let source = r#"{ "build": { "builder": "NIXPACKS", "buildCommand": "npm run build" },
            "deploy": { "startCommand": "node a.js", "preDeployCommand": ["x", 'y'] } }
            [deploy]
            preDeployCommand = "z"
            service('web', { start: `node b.js`, build: 'tsc' })"#;
        let pair = |key: &str, command: &str| (key.to_string(), command.to_string());
        assert_eq!(
            commands(source),
            [
                pair("buildCommand", "npm run build"),
                pair("startCommand", "node a.js"),
                pair("preDeployCommand", "x"),
                pair("preDeployCommand", "y"),
                pair("preDeployCommand", "z"),
                pair("start", "node b.js"),
                pair("build", "tsc"),
            ]
        );
    }

    #[test]
    fn a_start_command_runs_production_code() {
        let dir = project(&[
            (
                "railway.toml",
                "[deploy]\nstartCommand = \"node dist/server.js\"\npreDeployCommand = \"knex migrate:latest\"\n",
            ),
            ("src/server.ts", ""),
            (
                ".railway/railway.ts",
                "import { service } from 'railway/iac';\nservice('a', { start: 'npm start' });\n",
            ),
        ]);
        let found = setup(dir.path(), &declared(&[]), &json!({}));
        assert_eq!(found.production, strings(&["src/server.ts"]));
        assert_eq!(
            found.scripts,
            strings(&["node dist/server.js", "knex migrate:latest", "npm start"])
        );
        assert_eq!(found.packages, declared(&["railway"]));
        assert_eq!(found.files, strings(&["./.railway/railway.ts"]));
    }
}
