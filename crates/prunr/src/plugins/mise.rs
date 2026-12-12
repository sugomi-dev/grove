//! mise: the commands its tasks `run`, in `[tasks.<name>]` tables or as `[tasks]` entries
//! (`name = "cmd"`, `name = { run = "cmd" }`), as a string, a list or a multi-line string. A
//! command with a template (`{{arg(name="x")}}`) is left out: mise fills it in.

use std::path::{Path, PathBuf};

use super::{Context, Contribution, Plugin};

pub struct Mise;

impl Plugin for Mise {
    fn name(&self) -> &'static str {
        "mise"
    }

    fn enabled(&self, context: &Context) -> bool {
        !configs(context.root).is_empty()
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        for config in configs(context.root) {
            let source = std::fs::read_to_string(config).unwrap_or_default();
            contribution.scripts.extend(tasks(&source));
        }
    }
}

/// Its configuration files under `root`: `mise.toml`, `.mise.toml` and their variants
/// (`mise.local.toml`, `mise.production.toml`), and those in `mise/`, `.mise/` and `.config/`.
fn configs(root: &Path) -> Vec<PathBuf> {
    let name = regex::Regex::new(r"^\.?mise(\.[^/]+)?\.toml$").expect("the pattern compiles");
    let entries = std::fs::read_dir(root).into_iter().flatten().flatten();
    let mut found: Vec<PathBuf> = entries
        .map(|entry| entry.path())
        .filter(|path| {
            let file = path.file_name().unwrap_or_default().to_string_lossy();
            name.is_match(&file)
        })
        .collect();
    found.sort();
    for nested in [
        "mise/config.toml",
        ".mise/config.toml",
        ".config/mise.toml",
        ".config/mise/config.toml",
    ] {
        found.push(root.join(nested));
    }
    found.retain(|path| path.is_file());
    found
}

/// The commands the tasks of a mise configuration run.
fn tasks(source: &str) -> Vec<String> {
    let run = regex::Regex::new(r#"\brun\s*=\s*("(?:[^"\\]|\\.)*"|'[^']*'|\[[^\]]*\])"#)
        .expect("the pattern compiles");
    let mut found = Vec::new();
    let mut table = String::new();
    let mut lines = source.lines();
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && !trimmed.contains('=') {
            table = trimmed.trim_matches(['[', ']']).trim().to_string();
            continue;
        }
        let Some((key, value)) = trimmed.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = complete(value.trim(), &mut lines);
        let commands = if table.starts_with("tasks.") && ["run", "run_windows"].contains(&key) {
            strings(&value)
        } else if table == "tasks" && value.starts_with('{') {
            run.captures(&value)
                .map(|groups| strings(&groups[1]))
                .unwrap_or_default()
        } else if table == "tasks" {
            strings(&value)
        } else {
            continue;
        };
        found.extend(
            commands
                .into_iter()
                .filter(|command| !command.contains("{{")),
        );
    }
    found
}

/// A value with the lines it goes on over: a list up to its `]`, a multi-line string up to
/// its closing quotes.
fn complete<'a>(value: &str, lines: &mut impl Iterator<Item = &'a str>) -> String {
    let mut value = value.to_string();
    let close = match &value {
        value if value.starts_with("\"\"\"") => "\"\"\"",
        value if value.starts_with("'''") => "'''",
        value if value.starts_with('[') => "]",
        _ => return value,
    };
    // Past the opening quotes or bracket.
    let start = close.len().max(1);
    while !value.get(start..).is_some_and(|rest| rest.contains(close)) {
        let Some(line) = lines.next() else { break };
        value.push('\n');
        value.push_str(line);
    }
    value
}

/// The strings in a value: the text of a multi-line string, or each quoted string.
fn strings(value: &str) -> Vec<String> {
    for quotes in ["\"\"\"", "'''"] {
        if let Some(text) = value.strip_prefix(quotes) {
            let text = text.split(quotes).next().unwrap_or_default();
            return vec![text.trim().to_string()];
        }
    }
    let quoted =
        regex::Regex::new(r#""((?:[^"\\]|\\.)*)"|'([^']*)'"#).expect("the pattern compiles");
    quoted
        .captures_iter(value)
        .filter_map(|groups| groups.get(1).or_else(|| groups.get(2)))
        .map(|text| text.as_str().replace("\\\"", "\""))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::tasks;
    use serde_json::json;

    #[test]
    fn tasks_run_strings_lists_and_multi_line_strings() {
        let source = r#"
[tools]
node = "22"

[tasks]
a = "eslint ."
b = { run = "node b.js", description = "b" }
c = { description = "no run" }
d = ['node d.js']
e = []

[tasks.e]
description = "E"
run = "echo \"e\" {{arg(name='x')}}"

[tasks.f]
run = [
  "node f.js",
  'tsc',
]
run_windows = '''
node w.js
'''

[tasks.g]
run = """node g.js"""
alias = "x"
"#;
        assert_eq!(
            tasks(source),
            [
                "eslint .",
                "node b.js",
                "node d.js",
                "node f.js",
                "tsc",
                "node w.js",
                "node g.js"
            ]
        );
        assert_eq!(tasks("[tasks.x]\nrun = '''\nnode x.js"), ["node x.js"]);
    }

    #[test]
    fn every_configuration_is_read() {
        let dir = project(&[
            ("mise.toml", "[tasks.a]\nrun = \"node a.js\"\n"),
            (".mise.local.toml", "[tasks]\nb = \"node b.js\"\n"),
            (".config/mise/config.toml", "[tasks]\nc = \"node c.js\"\n"),
            ("misery.toml", "[tasks]\nd = \"node d.js\"\n"),
        ]);
        let found = setup(dir.path(), &declared(&[]), &json!({}));
        assert_eq!(
            found.scripts,
            strings(&["node b.js", "node a.js", "node c.js"])
        );
    }
}
