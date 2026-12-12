//! CI services: the commands their steps run are read like the scripts of `package.json`, so
//! the binaries they call are used and the files they run are entries.
//!
//! GitHub Actions: the `run` steps of `.github/workflows/*.yml` and of the actions in the
//! repository (`action.yml`, `.github/**/action.yml`), and the files a JavaScript action runs
//! (`runs.main`, `pre`, `post`), which are production code. Travis CI: the commands of the phases
//! of `.travis.yml`.

use std::path::{Path, PathBuf};

use super::{Context, Contribution, Plugin, normalize, source_file, yaml};

pub struct GithubActions;

pub struct Travis;

impl Plugin for GithubActions {
    fn name(&self) -> &'static str {
        "github-actions"
    }

    fn enabled(&self, context: &Context) -> bool {
        !workflows(context.root).is_empty() || !actions(context.root).is_empty()
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        for workflow in workflows(context.root) {
            let source = std::fs::read_to_string(workflow).unwrap_or_default();
            steps(&source, contribution);
        }
        for action in actions(context.root) {
            let source = std::fs::read_to_string(&action).unwrap_or_default();
            steps(&source, contribution);
            let using = yaml::values(&source, &["using"]).concat();
            if !using.iter().any(|using| using.starts_with("node")) {
                continue;
            }
            let folder = action.parent().unwrap_or(context.root);
            let folder = folder.strip_prefix(context.root).unwrap_or(folder);
            // Each path is relative to the action, and a built one is found in its sources.
            let base = context.root.join(folder);
            for path in yaml::values(&source, &["main", "pre", "post"]).concat() {
                let file = source_file(&base, &path).map(|file| normalize(&folder.join(file)));
                contribution.production.extend(file);
            }
        }
    }
}

/// The commands of the `run` steps of a workflow or an action.
fn steps(source: &str, contribution: &mut Contribution) {
    let commands = yaml::values(source, &["run"]).concat();
    contribution.scripts.extend(commands);
}

/// Whether a path is a YAML file.
fn is_yaml(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "yml" || extension == "yaml")
}

/// The workflows in `.github/workflows`, sorted.
fn workflows(root: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(root.join(".github/workflows"));
    let mut found: Vec<PathBuf> = entries
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| is_yaml(path) && path.is_file())
        .collect();
    found.sort();
    found
}

/// The actions of the repository: `action.yml` at the root, and in any folder of `.github`.
fn actions(root: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = ["action.yml", "action.yaml"]
        .iter()
        .map(|name| root.join(name))
        .filter(|path| path.is_file())
        .collect();
    let mut folders = vec![root.join(".github")];
    while let Some(folder) = folders.pop() {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .collect();
        entries.sort();
        for path in entries {
            let name = path.file_name().unwrap_or_default();
            if path.is_dir() {
                folders.push(path);
            } else if is_yaml(&path) && Path::new(name).file_stem() == Some("action".as_ref()) {
                found.push(path);
            }
        }
    }
    found
}

/// The phases of a build whose commands Travis CI runs.
const TRAVIS_PHASES: &[&str] = &[
    "before_install",
    "install",
    "before_script",
    "script",
    "before_cache",
    "after_success",
    "after_failure",
    "after_script",
    "before_deploy",
    "after_deploy",
];

impl Plugin for Travis {
    fn name(&self) -> &'static str {
        "travis"
    }

    fn enabled(&self, context: &Context) -> bool {
        context.root.join(".travis.yml").is_file()
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let source = std::fs::read_to_string(context.root.join(".travis.yml")).unwrap_or_default();
        let commands = yaml::values(&source, TRAVIS_PHASES).concat();
        contribution.scripts.extend(commands);
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn workflow_and_action_steps_are_scripts_and_a_node_action_runs_its_files() {
        let dir = project(&[
            (
                ".github/workflows/ci.yml",
                "jobs:\n  a:\n    steps:\n      - run: npm test\n      - run: |\n          tsc\n          \
                 node x.js\n",
            ),
            (".github/workflows/notes.md", "run: no"),
            (
                ".github/actions/setup/action.yaml",
                "runs:\n  using: composite\n  steps:\n    - run: node setup.js\n",
            ),
            (
                ".github/actions/js/action.yml",
                "runs:\n  using: node20\n  main: dist/index.js\n  post: post.js\n",
            ),
            (".github/actions/js/src/index.ts", ""),
            (".github/actions/js/post.js", ""),
            (".github/CODEOWNERS", ""),
            (
                "action.yml",
                "runs:\n  using: 'node24'\n  main: lib/main.js\n",
            ),
            ("lib/main.js", ""),
        ]);
        let found = setup(dir.path(), &declared(&[]), &json!({}));
        assert_eq!(
            found.scripts,
            strings(&["npm test", "tsc\nnode x.js", "node setup.js"])
        );
        assert_eq!(
            found.production,
            strings(&[
                "lib/main.js",
                ".github/actions/js/src/index.ts",
                ".github/actions/js/post.js",
            ])
        );
        let found = setup(project(&[]).path(), &declared(&[]), &json!({}));
        assert_eq!(found, Default::default());
    }

    #[test]
    fn travis_phases_are_scripts() {
        let dir = project(&[(
            ".travis.yml",
            "language: node_js\nbefore_install:\n  - npm i -g x\nscript: npm test\ndeploy:\n  \
             provider: npm\n",
        )]);
        let found = setup(dir.path(), &declared(&[]), &json!({}));
        assert_eq!(found.scripts, strings(&["npm i -g x", "npm test"]));
    }
}
