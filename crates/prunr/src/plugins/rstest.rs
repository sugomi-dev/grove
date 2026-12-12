//! Rstest (`@rstest/core`): its test files (`include`, `**/*.{test,spec}.*` by default) and
//! manual mocks (`__mocks__`), and what its configuration (`rstest.config.*`, or the one a script
//! passes with `--config`) loads: `setupFiles` and `globalSetup`, the `testEnvironment` and coverage
//! packages, the browser mode's packages and the names of `resolve.alias`. Projects written in
//! `projects` are read too.

use std::path::Path;

use serde_json::Value;

use super::{Context, Contribution, Plugin, names};

pub struct Rstest;

/// Rstest's default `include`.
const TESTS: &[&str] = &["**/*.{test,spec}.*"];

/// Manual mocks, wherever they are.
const MOCKS: &str = "**/__mocks__/**";

impl Plugin for Rstest {
    fn name(&self) -> &'static str {
        "@rstest/core"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        contribution.tests.push(MOCKS.into());
        let config = contribution.config_file(context.root, &["rstest.config"]);
        if config.is_some() {
            contribution.packages.insert(self.name().into());
        }
        let mut configs = vec![(String::new(), config.unwrap_or_default())];
        for name in context.configs_passed_to("rstest") {
            if let Some(config) = contribution.read(context.root, &name) {
                let folder = Path::new(name.trim_start_matches("./")).parent();
                configs.push((super::normalize(folder.unwrap_or(Path::new(""))), config));
            }
        }
        for (folder, config) in configs {
            let coverage = config["coverage"]["provider"].as_str();
            contribution.reference(&format!(
                "@rstest/coverage-{}",
                coverage.unwrap_or("istanbul")
            ));
            match &config["projects"] {
                Value::Array(projects) => {
                    for project in projects.iter().filter(|project| project.is_object()) {
                        configure(&folder, project, contribution);
                    }
                }
                _ => configure(&folder, &config, contribution),
            }
        }
    }
}

/// What one project, configured in the folder `folder`, adds.
fn configure(folder: &str, project: &Value, contribution: &mut Contribution) {
    let root = Path::new(folder).join(project["root"].as_str().unwrap_or_default());
    let root = super::normalize(&root);
    let at = |path: &str| {
        let path = path.replace("<rootDir>/", "");
        super::normalize(&Path::new(&root).join(path))
    };
    let first = contribution.tests.len();
    contribution.tests(&project["include"], TESTS);
    for glob in &mut contribution.tests[first..] {
        *glob = at(glob);
    }
    let environment = &project["testEnvironment"];
    match environment.as_str().or(environment["name"].as_str()) {
        None | Some("node") => {}
        Some(name) => contribution.reference(name),
    }
    for option in ["setupFiles", "globalSetup"] {
        for name in names(&project[option]) {
            match name.starts_with(['.', '<']) {
                true => contribution.reference(&format!("./{}", at(name))),
                false => contribution.reference(name),
            }
        }
    }
    if project["browser"]["enabled"] == Value::Bool(true) {
        contribution.reference("@rstest/browser");
        contribution.reference("playwright");
    }
    for (name, targets) in project["resolve"]["alias"]
        .as_object()
        .into_iter()
        .flatten()
    {
        let Some(target) = names(targets).first().copied() else {
            continue;
        };
        let target = match target.starts_with('.') {
            true => format!("./{}", at(target)),
            false => target.to_string(),
        };
        match name.strip_suffix('$') {
            Some(exact) => {
                contribution.alias_regex(&format!("^{}$", regex::escape(exact)), &target)
            }
            None => contribution.alias(name, &target),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_config_names_tests_setup_files_environment_coverage_and_aliases() {
        let dir = project(&[(
            "rstest.config.ts",
            r#"export default defineConfig({
                include: ["tests/**/*.test.ts"],
                testEnvironment: "jsdom",
                setupFiles: ["./tests/setup.ts", "<rootDir>/tests/env.ts", "dotenv/config"],
                globalSetup: "./global.ts",
                coverage: { provider: "v8" },
                browser: { enabled: true },
                resolve: { alias: { "@": "./src", "config$": "./src/config.ts", "pkg": ["other-pkg"], "off": false } },
            });"#,
        )]);
        let found = setup(dir.path(), &declared(&["@rstest/core"]), &json!({}));
        assert_eq!(found.tests, strings(&[super::MOCKS, "tests/**/*.test.ts"]));
        assert_eq!(
            found.files,
            strings(&[
                "./rstest.config.ts",
                "./tests/setup.ts",
                "./tests/env.ts",
                "./global.ts"
            ])
        );
        assert_eq!(
            found.packages,
            declared(&[
                "@rstest/browser",
                "@rstest/core",
                "@rstest/coverage-v8",
                "dotenv",
                "jsdom",
                "playwright"
            ])
        );
        let aliases: Vec<_> = ["@/a", "config", "configs", "pkg/x"]
            .iter()
            .map(|name| found.aliases.iter().find_map(|alias| alias.apply(name)))
            .collect();
        assert_eq!(
            aliases,
            [
                Some("./src/a".to_string()),
                Some("./src/config.ts".to_string()),
                None,
                Some("other-pkg/x".to_string())
            ]
        );
    }

    #[test]
    fn projects_and_a_config_a_script_passes_are_read_from_their_folders() {
        let dir = project(&[(
            "e2e/rstest.e2e.ts",
            r#"export default {
                coverage: {},
                projects: [
                    { root: "web", testEnvironment: { name: "happy-dom" } },
                    { testEnvironment: { name: "node" }, include: ["api/*.spec.ts"] },
                    "packages/*",
                ],
            };"#,
        )]);
        let manifest = json!({ "scripts": {
            "e2e": "rstest run --config ./e2e/rstest.e2e.ts",
            "gone": "rstest -c gone.ts"
        } });
        let found = setup(dir.path(), &declared(&["@rstest/core"]), &manifest);
        assert_eq!(
            found.tests,
            strings(&[
                super::MOCKS,
                "**/*.{test,spec}.*",
                "e2e/web/**/*.{test,spec}.*",
                "e2e/api/*.spec.ts",
            ])
        );
        assert_eq!(
            found.packages,
            declared(&["@rstest/coverage-istanbul", "happy-dom"])
        );
    }
}
