//! Taskfile (task): the commands its tasks run, under `cmds`, `cmd` and `defer`. A `task:`
//! item calls another task, not a command.

use super::{Context, Contribution, Plugin};

pub struct Taskfile;

/// Where task looks for its file, in order.
const CONFIGS: &[&str] = &[
    "Taskfile.yml",
    "taskfile.yml",
    "Taskfile.yaml",
    "taskfile.yaml",
    "Taskfile.dist.yml",
    "taskfile.dist.yml",
    "Taskfile.dist.yaml",
    "taskfile.dist.yaml",
];

impl Plugin for Taskfile {
    fn name(&self) -> &'static str {
        "taskfile"
    }

    fn enabled(&self, context: &Context) -> bool {
        CONFIGS.iter().any(|name| context.root.join(name).is_file())
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        // Task reads only the first one it finds.
        let source = CONFIGS
            .iter()
            .find_map(|name| std::fs::read_to_string(context.root.join(name)).ok())
            .unwrap_or_default();
        let commands = super::yaml::values(&source, &["cmds", "cmd", "defer"]);
        contribution.scripts.extend(commands.into_iter().flatten());
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_commands_of_its_tasks_are_scripts() {
        let dir = project(&[(
            "Taskfile.yml",
            "version: '3'\ntasks:\n  a:\n    cmds:\n      - eslint .\n      - task: b\n      \
             - defer: node c.js\n  b:\n    cmd: node b.js\n",
        )]);
        let found = setup(dir.path(), &declared(&[]), &json!({}));
        assert_eq!(
            found.scripts,
            strings(&["eslint .", "node c.js", "node b.js"])
        );
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["taskfile"]), &json!({}));
        assert!(found.scripts.is_empty());
    }

    #[test]
    fn only_the_first_file_task_finds_is_read() {
        // Task reads the first file it finds, and on Windows `Taskfile.yml` is `taskfile.yml`.
        let dir = project(&[
            (
                "Taskfile.yml",
                "version: '3'
tasks:
  a:
    cmd: node a.js
",
            ),
            (
                "Taskfile.dist.yml",
                "version: '3'
tasks:
  b:
    cmd: node b.js
",
            ),
        ]);
        let found = setup(dir.path(), &declared(&[]), &json!({}));
        assert_eq!(found.scripts, strings(&["node a.js"]));
    }
}
