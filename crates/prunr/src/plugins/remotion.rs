//! Remotion: `remotion.config.*` is tool code, and the entry point it sets
//! (`Config.setEntryPoint("./src/index.ts")`, else `remotion/index.*` or `src/remotion/index.*`)
//! is a production entry, like the one a script passes to the CLI (`remotion render src/x.ts`,
//! `remotion lambda sites create src/x.ts`). `remotion lambda` and `remotion cloudrun` run
//! packages of their own.

use super::{Context, Contribution, Plugin, source_file};

pub struct Remotion;

/// The commands of the CLI whose first argument is the entry point.
const ENTRY_COMMANDS: &[&str] = &[
    "studio",
    "preview",
    "bundle",
    "render",
    "still",
    "compositions",
    "benchmark",
];

impl Plugin for Remotion {
    fn name(&self) -> &'static str {
        "remotion"
    }

    fn enabled(&self, context: &Context) -> bool {
        ["remotion", "@remotion/cli"]
            .iter()
            .any(|name| context.declared.contains(*name))
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let set = regex::Regex::new(r#"\.setEntryPoint\(\s*["'`]([^"'`]+)["'`]\s*\)"#)
            .expect("the pattern compiles");
        let config = ["remotion.config.ts", "remotion.config.js"]
            .iter()
            .find(|name| context.root.join(name).is_file())
            .map(|name| {
                contribution.read(context.root, name);
                std::fs::read_to_string(context.root.join(name)).unwrap_or_default()
            })
            .unwrap_or_default();
        let entries: Vec<&str> = set
            .captures_iter(&config)
            .filter_map(|captures| captures.get(1))
            .map(|entry| entry.as_str())
            .collect();
        match entries.is_empty() {
            true => contribution
                .production
                .extend(["remotion/index.*", "src/remotion/index.*"].map(String::from)),
            false => {
                for entry in entries {
                    contribution
                        .production
                        .extend(source_file(context.root, entry));
                }
            }
        }
        for arguments in context.arguments("remotion") {
            contribution.packages.insert("@remotion/cli".into());
            let words: Vec<&str> = arguments
                .iter()
                .map(String::as_str)
                .filter(|word| !word.starts_with('-'))
                .collect();
            let entry = match words.as_slice() {
                ["lambda", rest @ ..] => {
                    contribution.packages.insert("@remotion/lambda".into());
                    match rest {
                        ["sites", "create", entry, ..] => Some(*entry),
                        _ => None,
                    }
                }
                ["cloudrun", ..] => {
                    contribution.packages.insert("@remotion/cloudrun".into());
                    None
                }
                [command, entry, ..] if ENTRY_COMMANDS.contains(command) => Some(*entry),
                _ => None,
            };
            if let Some(entry) = entry {
                contribution
                    .production
                    .extend(source_file(context.root, entry));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_entry_point_is_the_one_the_config_sets_or_a_default() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["@remotion/cli"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&["remotion/index.*", "src/remotion/index.*"])
        );
        assert!(found.files.is_empty());
        let dir = project(&[
            (
                "remotion.config.ts",
                "import { Config } from '@remotion/cli/config';\nConfig.setEntryPoint('./src/index.ts');\n",
            ),
            ("src/index.ts", ""),
        ]);
        let found = setup(dir.path(), &declared(&["remotion"]), &json!({}));
        assert_eq!(found.production, strings(&["src/index.ts"]));
        assert_eq!(found.files, strings(&["./remotion.config.ts"]));
    }

    #[test]
    fn the_cli_names_entries_and_the_lambda_and_cloudrun_packages() {
        let dir = project(&[("src/a.ts", ""), ("src/b.ts", "")]);
        let manifest = json!({ "scripts": {
            "render": "remotion render src/a.ts Main out.mp4 --codec h264",
            "site": "remotion lambda sites create src/b.ts --site-name x",
            "lambda": "remotion lambda functions deploy",
            "cloud": "remotion cloudrun services deploy",
            "upgrade": "remotion upgrade",
            "none": "remotion"
        } });
        let found = setup(dir.path(), &declared(&["remotion"]), &manifest);
        assert_eq!(
            found.production,
            strings(&[
                "remotion/index.*",
                "src/remotion/index.*",
                "src/a.ts",
                "src/b.ts"
            ])
        );
        assert_eq!(
            found.packages,
            declared(&["@remotion/cli", "@remotion/cloudrun", "@remotion/lambda"])
        );
    }
}
