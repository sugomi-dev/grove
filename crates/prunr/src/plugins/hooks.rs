//! Git hook managers that install themselves, so nothing in the project runs them: pre-commit
//! (which runs scripts of `package.json`), and git-hooks, whose hooks are the files in
//! `.githooks/<hook>/`: a shell script's commands are read like scripts, a JavaScript one is
//! loaded.

use super::{Context, Contribution, Plugin};

pub struct PreCommit;

pub struct GitHooks;

/// The packages of pre-commit.
const PRE_COMMIT: &[&str] = &["pre-commit", "@fastify/pre-commit"];

impl Plugin for PreCommit {
    fn name(&self) -> &'static str {
        "pre-commit"
    }

    fn enabled(&self, context: &Context) -> bool {
        PRE_COMMIT
            .iter()
            .any(|package| context.declared.contains(*package))
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let declared = PRE_COMMIT
            .iter()
            .filter(|package| context.declared.contains(**package));
        contribution
            .packages
            .extend(declared.map(|package| package.to_string()));
    }
}

/// The extensions of the hooks git-hooks loads as modules.
const MODULES: &[&str] = &["js", "cjs", "mjs", "ts", "cts", "mts"];

impl Plugin for GitHooks {
    fn name(&self) -> &'static str {
        "git-hooks"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        contribution.packages.insert(self.name().to_string());
        let hooks = std::fs::read_dir(context.root.join(".githooks"));
        let mut files: Vec<std::path::PathBuf> = hooks
            .into_iter()
            .flatten()
            .flatten()
            .flat_map(|hook| {
                std::fs::read_dir(hook.path())
                    .into_iter()
                    .flatten()
                    .flatten()
            })
            .map(|file| file.path())
            .collect();
        files.sort();
        for file in files {
            let name = file.strip_prefix(context.root).unwrap_or(&file);
            let name = name.to_string_lossy().replace('\\', "/");
            match file.extension().and_then(|extension| extension.to_str()) {
                Some(extension) if MODULES.contains(&extension) => {
                    contribution.module(context.root, &name);
                }
                Some(extension) if extension != "sh" => {}
                _ => {
                    let source = std::fs::read_to_string(&file).unwrap_or_default();
                    contribution
                        .scripts
                        .extend(super::tools::shell_commands(&source));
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
    fn pre_commit_is_used_when_declared() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["@fastify/pre-commit"]), &json!({}));
        assert_eq!(found.packages, declared(&["@fastify/pre-commit"]));
    }

    #[test]
    fn git_hooks_runs_the_scripts_and_modules_in_its_folders() {
        let dir = project(&[
            (".githooks/pre-commit/lint", "#!/bin/sh\n# lint\neslint .\n"),
            (".githooks/pre-commit/types.sh", "tsc --noEmit\n"),
            (".githooks/pre-commit/README.md", "not run"),
            (
                ".githooks/pre-push/check.js",
                "require('../../tools/check');",
            ),
            (".githooks/notes", ""),
        ]);
        let found = setup(dir.path(), &declared(&["git-hooks"]), &json!({}));
        assert_eq!(found.scripts, strings(&["eslint .", "tsc --noEmit"]));
        assert_eq!(
            found.files,
            strings(&["./.githooks/pre-push/check.js", "./tools/check"])
        );
        assert_eq!(found.packages, declared(&["git-hooks"]));
    }
}
