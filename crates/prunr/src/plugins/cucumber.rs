//! Cucumber (`@cucumber/cucumber`): the support code its configuration (`cucumber.json`, `.yaml`,
//! `.yml`, `.js`, `.cjs` or `.mjs`) loads with `import` and `require`, in every profile
//! (`features/**/*.{js,cjs,mjs}` by default), and the packages of `requireModule` and of the
//! custom formatters of `format`.

use serde_json::Value;

use super::{Context, Contribution, Plugin, names, tools};

pub struct Cucumber;

const CONFIGS: &[&str] = &[
    "cucumber.json",
    "cucumber.yaml",
    "cucumber.yml",
    "cucumber.js",
    "cucumber.cjs",
    "cucumber.mjs",
];

/// The support code Cucumber imports when the configuration names none.
const SUPPORT: &str = "features/**/*.{js,cjs,mjs}";

/// The options of a profile this plugin reads.
const OPTIONS: &[&str] = &["import", "require", "requireModule", "format"];

/// The formatters Cucumber ships with.
const FORMATTERS: &[&str] = &[
    "html",
    "json",
    "junit",
    "message",
    "pretty",
    "progress",
    "progress-bar",
    "rerun",
    "snippets",
    "summary",
    "usage",
    "usage-json",
];

impl Plugin for Cucumber {
    fn name(&self) -> &'static str {
        "@cucumber/cucumber"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        contribution.tests.push(SUPPORT.into());
        let Some(config) = CONFIGS
            .iter()
            .find_map(|name| load(context, name, contribution))
        else {
            return;
        };
        contribution.packages.insert(self.name().into());
        // A configuration is a profile, or an object whose values are profiles (`default`).
        let profiles: Vec<&Value> = match OPTIONS.iter().any(|key| !config[key].is_null()) {
            true => vec![&config],
            false => config
                .as_object()
                .into_iter()
                .flat_map(|o| o.values())
                .collect(),
        };
        for profile in profiles {
            let support = names(&profile["import"])
                .into_iter()
                .chain(names(&profile["require"]));
            for path in support.filter(|path| !path.starts_with('!')) {
                let path = path.trim_start_matches("./").trim_end_matches('/');
                contribution
                    .tests
                    .push(match context.root.join(path).is_dir() {
                        true => format!("{path}/**"),
                        false => path.to_string(),
                    });
            }
            for module in names(&profile["requireModule"]) {
                contribution.reference(module);
            }
            for format in names(&profile["format"]) {
                // `name:target`, where the name can be quoted (`"./f.js":"out.txt"`).
                let name = match format.strip_prefix('"') {
                    Some(quoted) => quoted.split('"').next().unwrap_or_default(),
                    None => format.split(':').next().unwrap_or_default(),
                };
                if !FORMATTERS.contains(&name) {
                    contribution.reference(name);
                }
            }
        }
    }
}

/// A configuration: JavaScript or JSON read statically, or the options of a YAML one, from
/// every profile.
fn load(context: &Context, name: &str, contribution: &mut Contribution) -> Option<Value> {
    if !name.ends_with(".yaml") && !name.ends_with(".yml") {
        return contribution.read(context.root, name);
    }
    let source = std::fs::read_to_string(context.root.join(name)).ok()?;
    let options = OPTIONS.iter().map(|key| {
        let values = tools::yaml_values(&source, &[key]);
        (
            key.to_string(),
            values.into_iter().map(Value::String).collect(),
        )
    });
    Some(Value::Object(options.collect()))
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_profiles_of_a_config_name_support_code_modules_and_formatters() {
        let dir = project(&[
            (
                "cucumber.json",
                r#"{
                    "default": { "import": ["steps/**/*.ts", "!steps/skip/**"], "format": ["summary", "\"./fmt.js\":\"out.txt\"", ["@x/formatter", "out.txt"]] },
                    "ci": { "require": ["support/"], "requireModule": ["ts-node/register"] }
                }"#,
            ),
            ("support/world.js", ""),
        ]);
        let found = setup(dir.path(), &declared(&["@cucumber/cucumber"]), &json!({}));
        assert_eq!(
            found.tests,
            strings(&[super::SUPPORT, "steps/**/*.ts", "support/**"])
        );
        assert_eq!(
            found.packages,
            declared(&["@cucumber/cucumber", "@x/formatter", "ts-node"])
        );
        assert_eq!(found.files, strings(&["./cucumber.json", "./fmt.js"]));
    }

    #[test]
    fn a_javascript_profile_a_yaml_config_or_none_are_read() {
        let dir = project(&[(
            "cucumber.mjs",
            r#"export default { import: ["steps/*.js"], format: ["html:report.html"] };"#,
        )]);
        let found = setup(dir.path(), &declared(&["@cucumber/cucumber"]), &json!({}));
        assert_eq!(found.tests, strings(&[super::SUPPORT, "steps/*.js"]));
        assert_eq!(found.packages, declared(&["@cucumber/cucumber"]));
        let dir = project(&[(
            "cucumber.yaml",
            "default:\n  requireModule:\n    - tsx\nci:\n  import: [features/ci/*.ts]\n",
        )]);
        let found = setup(dir.path(), &declared(&["@cucumber/cucumber"]), &json!({}));
        assert_eq!(found.tests, strings(&[super::SUPPORT, "features/ci/*.ts"]));
        assert_eq!(found.packages, declared(&["@cucumber/cucumber", "tsx"]));
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["@cucumber/cucumber"]), &json!({}));
        assert_eq!(found.tests, strings(&[super::SUPPORT]));
        assert!(found.packages.is_empty());
    }
}
