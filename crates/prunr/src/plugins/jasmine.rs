//! Jasmine: the specs and helpers of `spec/support/jasmine.json` (or `.js`, `.cjs`, `.mjs`, or
//! the one a script passes with `--config`), relative to its `spec_dir`, else
//! `spec/**/*[sS]pec.{js,mjs}` and `spec/helpers/**`; the files a script passes; and the modules
//! of `requires` and `loader`.

use super::{Context, Contribution, Plugin, names};

pub struct Jasmine;

/// Jasmine's default specs.
const SPECS: &str = "spec/**/*[sS]pec.{js,mjs}";

/// The helpers `jasmine init` sets up.
const HELPERS: &str = "spec/helpers/**/*.{js,mjs}";

impl Plugin for Jasmine {
    fn name(&self) -> &'static str {
        "jasmine"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let mut configs: Vec<String> = ["json", "js", "cjs", "mjs"]
            .iter()
            .map(|extension| format!("spec/support/jasmine.{extension}"))
            .filter(|name| context.root.join(name).is_file())
            .take(1)
            .collect();
        configs.extend(context.configs_passed_to("jasmine"));
        let configs: Vec<_> = configs
            .iter()
            .filter_map(|name| contribution.read(context.root, name))
            .collect();
        if configs.is_empty() {
            contribution.tests.extend([SPECS.into(), HELPERS.into()]);
        }
        for config in configs {
            let dir = config["spec_dir"].as_str().unwrap_or_default();
            let at = |pattern: &str| {
                let path = std::path::Path::new(dir).join(pattern.trim_start_matches("./"));
                path.to_string_lossy().replace('\\', "/")
            };
            let specs = names(&config["spec_files"]);
            match specs.is_empty() {
                true => contribution.tests.push(SPECS.into()),
                false => contribution.tests.extend(
                    specs
                        .into_iter()
                        .filter(|spec| !spec.starts_with('!'))
                        .map(at),
                ),
            }
            let helpers = names(&config["helpers"]).into_iter();
            contribution
                .tests
                .extend(helpers.filter(|helper| !helper.starts_with('!')).map(at));
            let modules = names(&config["requires"]).into_iter();
            for module in modules.chain(config["loader"].as_str()) {
                contribution.reference(module);
            }
        }
        // The specs a script passes (`jasmine spec/a.spec.js`).
        for arguments in context.arguments("jasmine") {
            contribution.test_arguments(context.root, &arguments, &[]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn specs_and_helpers_are_relative_to_the_spec_dir_and_requires_are_loaded() {
        let dir = project(&[
            (
                "spec/support/jasmine.json",
                r#"{ "spec_dir": "spec", "spec_files": ["**/*[sS]pec.js", "!**/skip/**"], "helpers": ["./helpers/**/*.js", "!x"], "requires": ["@babel/register", "./setup.js"], "loader": "tsx" }"#,
            ),
            ("e2e.json", r#"{ "spec_dir": "e2e", "helpers": [] }"#),
            ("e2e/a.spec.js", ""),
        ]);
        let manifest = json!({ "scripts": {
            "test": "jasmine",
            "e2e": "jasmine --config=e2e.json e2e/a.spec.js",
            "gone": "jasmine --config gone.json"
        } });
        let found = setup(dir.path(), &declared(&["jasmine"]), &manifest);
        assert_eq!(
            found.tests,
            strings(&[
                "spec/**/*[sS]pec.js",
                "spec/helpers/**/*.js",
                super::SPECS,
                "e2e/a.spec.js",
                "e2e/**",
            ])
        );
        assert_eq!(found.packages, declared(&["@babel/register", "tsx"]));
        assert_eq!(
            found.files,
            strings(&["./spec/support/jasmine.json", "./e2e.json", "./setup.js"])
        );
    }

    #[test]
    fn without_a_config_the_defaults_are_the_specs() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["jasmine"]), &json!({}));
        assert_eq!(found.tests, strings(&[super::SPECS, super::HELPERS]));
    }
}
