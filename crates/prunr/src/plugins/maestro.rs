//! Maestro: with a `.maestro` folder, the JavaScript files its flows run with `runScript` (also as
//! `file:` under it, at any depth: in `onFlowStart`, `repeat`, `retry`...) are test code, relative
//! to the flow.

use std::path::Path;

use super::{Context, Contribution, Plugin};

pub struct Maestro;

impl Plugin for Maestro {
    fn name(&self) -> &'static str {
        "maestro"
    }

    fn enabled(&self, context: &Context) -> bool {
        context.root.join(".maestro").is_dir()
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        for flow in flows(&context.root.join(".maestro")) {
            let source = std::fs::read_to_string(&flow).unwrap_or_default();
            let folder = flow
                .parent()
                .and_then(|dir| dir.strip_prefix(context.root).ok());
            let folder = folder.unwrap_or(Path::new(""));
            for script in scripts(&source) {
                contribution
                    .tests
                    .push(super::normalize(&folder.join(script)));
            }
        }
    }
}

/// The flows in a folder and the folders under it, sorted.
fn flows(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    for path in entries.map(|entry| entry.path()) {
        if path.is_dir() {
            found.extend(flows(&path));
        } else if path
            .extension()
            .is_some_and(|extension| extension == "yaml" || extension == "yml")
        {
            found.push(path);
        }
    }
    found.sort();
    found
}

/// The JavaScript files a flow runs: the value of each `runScript:` or `file:` that is one.
fn scripts(source: &str) -> Vec<&str> {
    source
        .lines()
        .map(|line| line.trim().trim_start_matches("- ").trim_start())
        .filter_map(|line| line.split_once(':'))
        .filter(|(key, _)| ["runScript", "file"].contains(key))
        .map(|(_, value)| value.trim().trim_matches(['"', '\'']))
        .filter(|value| value.ends_with(".js"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_scripts_flows_run_are_test_code() {
        let dir = project(&[
            (
                ".maestro/login.yaml",
                "appId: x\nonFlowStart:\n  - runScript: ../scripts/seed.js\n---\n- runScript:\n    \
                 file: \"../scripts/check.js\"\n- runFlow: common/out.yaml\n- runFlow:\n    file: other.yaml\n",
            ),
            (
                ".maestro/common/out.yml",
                "- repeat:\n    commands:\n      - runScript: tap.js\n",
            ),
            (".maestro/notes.md", "runScript: no.js"),
        ]);
        let found = setup(dir.path(), &declared(&[]), &json!({}));
        assert_eq!(
            found.tests,
            strings(&[
                ".maestro/common/tap.js",
                "scripts/seed.js",
                "scripts/check.js"
            ])
        );
        let dir = project(&[]);
        assert!(
            setup(dir.path(), &declared(&[]), &json!({}))
                .tests
                .is_empty()
        );
    }
}
