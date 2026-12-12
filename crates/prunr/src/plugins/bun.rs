//! Bun: the modules `bunfig.toml` preloads, for `bun run` and for `bun test`. The files
//! `bun test` runs are found by the test runners, from the scripts.

use super::{Context, Contribution, Plugin};

pub struct Bun;

impl Plugin for Bun {
    fn name(&self) -> &'static str {
        "bun"
    }

    fn enabled(&self, context: &Context) -> bool {
        context.root.join("bunfig.toml").is_file()
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let source = std::fs::read_to_string(context.root.join("bunfig.toml")).unwrap_or_default();
        for name in preloads(&source) {
            contribution.reference(&name);
        }
    }
}

/// The modules the `preload` keys of a `bunfig.toml` name, in any table: a string, or an array
/// of them over one or more lines.
fn preloads(source: &str) -> Vec<String> {
    let strings = regex::Regex::new(r#""([^"]*)"|'([^']*)'"#).expect("the pattern compiles");
    let mut found = Vec::new();
    let mut lines = source.lines();
    while let Some(line) = lines.next() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != "preload" {
            continue;
        }
        let mut value = value.to_string();
        if value.trim_start().starts_with('[') {
            while !value.contains(']') {
                let Some(next) = lines.next() else { break };
                value.push_str(next);
            }
        }
        found.extend(strings.captures_iter(&value).filter_map(|groups| {
            let text = groups.get(1).or_else(|| groups.get(2))?;
            Some(text.as_str().to_string())
        }));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::preloads;
    use serde_json::json;

    #[test]
    fn preloads_are_strings_or_arrays_in_any_table() {
        let source = "preload = './a.ts'\n[test]\npreload = [\n  \"./b.ts\",\n  'c'\n]\n\
                      coverage = true\nother = 1\n[run]\npreload = [\"d\"\n";
        assert_eq!(preloads(source), ["./a.ts", "./b.ts", "c", "d"]);
    }

    #[test]
    fn bunfig_preloads_are_files_and_packages() {
        let dir = project(&[(
            "bunfig.toml",
            "[test]\npreload = [\"./setup.ts\", \"@x/y/z\"]\n",
        )]);
        let found = setup(dir.path(), &declared(&[]), &json!({}));
        assert_eq!(found.files, strings(&["./setup.ts"]));
        assert_eq!(found.packages, declared(&["@x/y"]));
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["bun"]), &json!({}));
        assert!(found.files.is_empty());
    }
}
