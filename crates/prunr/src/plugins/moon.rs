//! moonrepo: the commands of the tasks in `moon.yml` and in the shared `.moon/tasks.yml` and
//! `.moon/tasks/*.yml`. A `command` given as a list is one command, its words.

use super::{Context, Contribution, Plugin};

pub struct Moon;

impl Plugin for Moon {
    fn name(&self) -> &'static str {
        "@moonrepo/cli"
    }

    fn enabled(&self, context: &Context) -> bool {
        context.declared.contains(self.name()) || !configs(context.root).is_empty()
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let configs = configs(context.root);
        // Its configuration is what runs it: `moon run` needs no script.
        if !configs.is_empty() {
            contribution.packages.insert(self.name().to_string());
        }
        for config in configs {
            let source = std::fs::read_to_string(&config).unwrap_or_default();
            let commands = super::yaml::values(&source, &["command", "script"]);
            contribution
                .scripts
                .extend(commands.iter().map(|words| words.join(" ")));
        }
    }
}

/// The configuration files of moon's tasks that exist under `root`.
fn configs(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    let shared = std::fs::read_dir(root.join(".moon/tasks"))
        .into_iter()
        .flatten();
    let mut shared: Vec<std::path::PathBuf> = shared
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "yml"))
        .collect();
    shared.sort();
    let mut found = vec![root.join("moon.yml"), root.join(".moon/tasks.yml")];
    found.extend(shared);
    found.retain(|path| path.is_file());
    found
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn task_commands_and_scripts_are_read_from_every_config() {
        let dir = project(&[
            ("moon.yml", "tasks:\n  a:\n    command: [tsc, --build]\n"),
            (
                ".moon/tasks.yml",
                "tasks:\n  b:\n    script: 'eslint . && prettier -c .'\n",
            ),
            (
                ".moon/tasks/node.yml",
                "tasks:\n  c:\n    command:\n      - node\n      - x.js\n",
            ),
            (".moon/tasks/notes.md", "command: no"),
        ]);
        let found = setup(dir.path(), &declared(&[]), &json!({}));
        assert_eq!(
            found.scripts,
            strings(&["tsc --build", "eslint . && prettier -c .", "node x.js"])
        );
        assert_eq!(found.packages, declared(&["@moonrepo/cli"]));
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["@moonrepo/cli"]), &json!({}));
        assert!(found.scripts.is_empty() && found.packages.is_empty());
    }
}
