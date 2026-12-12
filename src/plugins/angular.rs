//! Angular: the entries are the files `angular.json` names for each project's targets (the
//! `main` or `browser` of a build, its `server`, the `scripts` it bundles), the specs are tests,
//! and its builders and polyfills are packages no file imports. The compiled code imports `tslib`
//! (the CLI compiles with `importHelpers`).
//!
//! `angular.json` is JSON: it is read, never run. The components a module or a route uses are
//! already in the graph: `main.ts` imports them, directly or with `import()`.

use serde_json::Value;

use super::{Context, Contribution, Plugin};

pub struct Angular;

/// The options of a target that name its entry files.
const ENTRY_OPTIONS: &[&str] = &["main", "browser", "server", "scripts"];

/// The packages the Angular CLI loads to build any project.
const TOOLING: &[&str] = &["@angular/cli", "@angular/compiler-cli"];

impl Plugin for Angular {
    fn name(&self) -> &'static str {
        "@angular/core"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        contribution.tests.push("**/*.spec.ts".into());
        contribution
            .production_packages
            .extend(["@angular/compiler", "rxjs", "tslib"].map(String::from));
        let Some(workspace) = std::fs::read_to_string(context.root.join("angular.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        else {
            return;
        };
        contribution
            .packages
            .extend(TOOLING.iter().map(|package| package.to_string()));
        let Value::Object(projects) = &workspace["projects"] else {
            return;
        };
        for project in projects.values() {
            let targets = match &project["architect"] {
                Value::Null => &project["targets"],
                architect => architect,
            };
            let Value::Object(targets) = targets else {
                continue;
            };
            for (name, target) in targets {
                target_contribution(name == "test", target, contribution);
            }
        }
    }
}

/// What a target (`build`, `serve`, `test`) of a project adds: its builder's package, its
/// polyfills, its entries (test code in the `test` target) and its Karma configuration.
fn target_contribution(test: bool, target: &Value, contribution: &mut Contribution) {
    if let Some(builder) = target["builder"].as_str() {
        let package = builder.split(':').next().unwrap_or_default();
        contribution.packages.insert(package.to_string());
    }
    let options = &target["options"];
    for polyfill in strings(&options["polyfills"]) {
        if is_file(polyfill) {
            push(contribution, test, polyfill);
        } else {
            let package = sugomi_core::resolve::package_name(polyfill).to_string();
            match test {
                true => contribution.packages.insert(package),
                false => contribution.production_packages.insert(package),
            };
        }
    }
    for option in ENTRY_OPTIONS {
        for path in strings(&options[*option])
            .into_iter()
            .filter(|p| is_file(p))
        {
            push(contribution, test, path);
        }
    }
    if let Some(karma) = options["karmaConfig"].as_str() {
        contribution.packages.insert("karma".into());
        contribution
            .files
            .push(format!("./{}", karma.trim_start_matches("./")));
    }
}

/// Adds a file `angular.json` names: a test file in the `test` target, else a production entry.
fn push(contribution: &mut Contribution, test: bool, path: &str) {
    let path = path.trim_start_matches("./").to_string();
    match test {
        true => contribution.tests.push(path),
        false => contribution.production.push(path),
    }
}

/// Whether an option names a source file (`src/main.ts`) rather than a package (`zone.js`,
/// `zone.js/testing`) or a file inside one (`node_modules/jquery/dist/jquery.js`).
fn is_file(path: &str) -> bool {
    let path = path.trim_start_matches("./");
    let source = [".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs"]
        .iter()
        .any(|extension| path.ends_with(extension));
    source && path.contains('/') && !path.starts_with('@') && !path.starts_with("node_modules/")
}

/// The strings of an option: one string, a list of them, or objects with an `input` (the
/// `{ input, bundleName }` form of `scripts`).
fn strings(value: &Value) -> Vec<&str> {
    let items: Vec<&Value> = match value {
        Value::Array(items) => items.iter().collect(),
        value => vec![value],
    };
    items
        .into_iter()
        .filter_map(|item| item.as_str().or_else(|| item["input"].as_str()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::is_file;
    use serde_json::json;

    #[test]
    fn targets_name_entries_tests_builders_polyfills_and_karma() {
        let dir = project(&[(
            "angular.json",
            r#"{ "projects": {
                "app": { "architect": {
                    "build": {
                        "builder": "@angular-devkit/build-angular:application",
                        "options": {
                            "browser": "src/main.ts",
                            "server": "./src/main.server.ts",
                            "polyfills": ["zone.js", "src/polyfills.ts"],
                            "scripts": [{ "input": "src/legacy.js", "bundleName": "legacy" }, "node_modules/jquery/dist/jquery.js"]
                        }
                    },
                    "test": {
                        "builder": "@angular-devkit/build-angular:karma",
                        "options": { "main": "src/test.ts", "polyfills": ["zone.js/testing"], "karmaConfig": "./karma.conf.js" }
                    }
                } },
                "lib": { "targets": { "build": { "builder": "@angular/build:ng-packagr" }, "lint": {} } },
                "empty": {}
            } }"#,
        )]);
        let found = setup(dir.path(), &declared(&["@angular/core"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&[
                "src/polyfills.ts",
                "src/main.ts",
                "src/main.server.ts",
                "src/legacy.js"
            ])
        );
        assert_eq!(found.tests, strings(&["**/*.spec.ts", "src/test.ts"]));
        assert_eq!(found.files, strings(&["./karma.conf.js"]));
        assert_eq!(
            found.packages,
            declared(&[
                "@angular-devkit/build-angular",
                "@angular/build",
                "@angular/cli",
                "@angular/compiler-cli",
                "karma",
                "zone.js",
            ])
        );
        assert_eq!(
            found.production_packages,
            declared(&["@angular/compiler", "rxjs", "tslib", "zone.js"])
        );
    }

    #[test]
    fn without_angular_json_only_the_specs_and_runtime_packages() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["@angular/core"]), &json!({}));
        assert_eq!(found.tests, strings(&["**/*.spec.ts"]));
        assert!(found.packages.is_empty() && found.production.is_empty());
        let dir = project(&[("angular.json", r#"{ "version": 1 }"#)]);
        let found = setup(dir.path(), &declared(&["@angular/core"]), &json!({}));
        assert!(found.packages.contains("@angular/cli"));
        assert!(found.production.is_empty());
    }

    #[test]
    fn a_package_is_not_a_file() {
        assert!(is_file("src/main.ts"));
        assert!(!is_file("main.ts"));
        assert!(!is_file("zone.js"));
        assert!(!is_file("zone.js/testing"));
        assert!(!is_file("@angular/localize/init"));
        assert!(!is_file("node_modules/jquery/dist/jquery.js"));
    }
}
