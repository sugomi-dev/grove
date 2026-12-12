//! Ember (`ember-cli`, `ember-source`): the resolver finds the app's files by their folder, so
//! what is under `app/` (the app, the router, the components, routes, services...) and
//! `addon/` is a production entry, and `ember-cli-build.js`, `config/`, the blueprints, the
//! server mocks and the tests are the development ones. The app's modules are named after the
//! package (`my-app/utils/x` is `app/utils/x`, `my-app/tests/...` is `tests/...`; `dummy/` in an
//! addon), and the in-repo addons of `ember-addon.paths` after theirs. The modules ember-source
//! provides (`@ember/*`, `@glimmer/tracking`...) and Embroider's virtual ones are not packages to
//! declare, and the classic addons installed are used. The scripts of a `.gjs`/`.gts` file are its
//! `import` statements: the rest is JavaScript with `<template>` tags.

use regex::Regex;
use serde_json::Value;

use super::compile::{Compiled, Compiler, keep};
use super::{Context, Contribution, Plugin};

pub struct Ember;

/// The packages that enable the plugin.
const PACKAGES: &[&str] = &["ember-cli", "ember-source"];

/// The files the resolver loads from the app folder.
fn app(dir: &str) -> Vec<String> {
    vec![
        format!("{dir}/styles/app.{{css,scss,sass,less,styl}}"),
        format!("{dir}/{{app,router,resolver}}.{{js,ts}}"),
        format!(
            "{dir}/{{adapters,components,controllers,helpers,initializers,instance-initializers,\
             locations,models,modifiers,routes,serializers,services,templates,transforms}}/**/*.\
             {{js,ts,gjs,gts}}"
        ),
    ]
}

/// The development entries of an app or an addon.
const DEVELOPMENT: &[&str] = &[
    "ember-cli-build.{js,cjs,mjs}",
    "testem.{js,cjs,mjs}",
    "config/*.js",
    "blueprints/*/index.js",
    "server/index.js",
    "server/{mocks,proxies}/**/*.js",
    "tests/test-helper.{js,ts}",
    "tests/**/*{-,.}test.{js,ts,gjs,gts}",
    "tests/dummy/config/*.js",
    "addon-test-support/**/*.{js,ts,gjs,gts}",
];

/// The modules of ember-source, which an app imports without declaring them.
const PROVIDED: &[&str] = &[
    "@ember/application",
    "@ember/array",
    "@ember/canary-features",
    "@ember/component",
    "@ember/controller",
    "@ember/debug",
    "@ember/destroyable",
    "@ember/engine",
    "@ember/enumerable",
    "@ember/helper",
    "@ember/instrumentation",
    "@ember/modifier",
    "@ember/object",
    "@ember/owner",
    "@ember/reactive",
    "@ember/renderer",
    "@ember/routing",
    "@ember/runloop",
    "@ember/service",
    "@ember/template",
    "@ember/template-compilation",
    "@ember/template-compiler",
    "@ember/template-factory",
    "@ember/test",
    "@ember/utils",
    "@ember/version",
    "@glimmer/component",
    "@glimmer/tracking",
    "@embroider/virtual",
];

impl Plugin for Ember {
    fn name(&self) -> &'static str {
        PACKAGES[0]
    }

    fn enabled(&self, context: &Context) -> bool {
        PACKAGES.iter().any(|name| context.declared.contains(*name))
            || !context.manifest["peerDependencies"]["ember-source"].is_null()
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        for extension in ["gjs", "gts"] {
            let compiler = match extension {
                "gjs" => Compiler(compile_gjs),
                _ => Compiler(compile_gts),
            };
            contribution
                .compilers
                .insert(extension.to_string(), compiler);
        }
        let manifest = context.manifest;
        contribution
            .tests
            .extend(DEVELOPMENT.iter().map(|glob| glob.to_string()));
        contribution.tests.extend(app("tests/dummy/app"));
        contribution.production.extend(app("app"));
        contribution
            .production
            .push("addon/**/*.{js,ts,gjs,gts}".to_string());
        let addon = &manifest["ember-addon"];
        if let Some(main) = addon["main"].as_str() {
            contribution
                .production
                .push(globset::escape(&super::normalize(main.as_ref())));
        }
        for path in super::names(&addon["paths"]) {
            let path = super::normalize(path.as_ref());
            contribution.tests.push(format!("{path}/index.js"));
            contribution
                .production
                .push(format!("{path}/{{addon,app}}/**/*.{{js,ts,gjs,gts}}"));
            let nested = std::fs::read_to_string(context.root.join(&path).join("package.json"));
            let nested: Value = nested
                .ok()
                .and_then(|source| serde_json::from_str(&source).ok())
                .unwrap_or_default();
            if let Some(name) = nested["name"].as_str() {
                modules(context, name, &format!("{path}/addon"), contribution);
            }
        }
        let keywords = super::names(&manifest["keywords"]);
        if manifest["exports"].is_null() {
            if keywords.contains(&"ember-addon") {
                modules(context, "dummy/tests", "tests", contribution);
                modules(context, "dummy", "tests/dummy/app", contribution);
                contribution
                    .production
                    .push("app/**/*.{js,ts,gjs,gts}".to_string());
            } else if let Some(name) = manifest["name"].as_str() {
                modules(context, &format!("{name}/tests"), "tests", contribution);
                modules(context, name, "app", contribution);
            }
        }
        for module in PROVIDED
            .iter()
            .filter(|module| !context.declared.contains(**module))
        {
            contribution.alias(module, "virtual:ember");
        }
        for package in context.declared {
            if package == "ember-auto-import" {
                contribution.packages.insert("webpack".to_string());
            }
            if package == "ember-source" || classic_addon(context, package) {
                used(context, package, contribution);
            }
        }
    }
}

/// A package the build loads: used where `package.json` declares it, in production when it is
/// in `dependencies` (an addon's), else as tooling (an app's `devDependencies`).
fn used(context: &Context, package: &str, contribution: &mut Contribution) {
    match context.manifest["dependencies"][package].is_null() {
        true => contribution.packages.insert(package.to_string()),
        false => contribution.production_packages.insert(package.to_string()),
    };
}

/// The modules named `name/...` in `folder`: a `.gjs`/`.gts` file by its name without the
/// extension, which Node.js would not try, and the rest of the folder.
fn modules(context: &Context, name: &str, folder: &str, contribution: &mut Contribution) {
    let files = context.files.iter().filter_map(|path| {
        let relative = path.strip_prefix(context.root.join(folder)).ok()?;
        let extension = relative.extension()?;
        (extension == "gjs" || extension == "gts").then_some(relative)
    });
    for relative in files {
        let module = relative
            .with_extension("")
            .to_string_lossy()
            .replace('\\', "/");
        let file = relative.to_string_lossy().replace('\\', "/");
        contribution.alias(&format!("{name}/{module}"), &format!("./{folder}/{file}"));
    }
    contribution.alias(name, &format!("./{folder}"));
}

/// Whether an installed package is an Ember addon that does more than ship modules (a classic
/// one, or a v2 one with app files or implicit modules): the build loads it by name.
fn classic_addon(context: &Context, package: &str) -> bool {
    let manifest = context.root.ancestors().find_map(|dir| {
        let path = dir.join("node_modules").join(package).join("package.json");
        std::fs::read_to_string(path).ok()
    });
    let manifest: Value = manifest
        .and_then(|source| serde_json::from_str(&source).ok())
        .unwrap_or_default();
    if !super::names(&manifest["keywords"]).contains(&"ember-addon") {
        return false;
    }
    let meta = &manifest["ember-addon"];
    let implicit = [
        "app-js",
        "public-assets",
        "implicit-modules",
        "implicit-scripts",
        "implicit-styles",
        "renamed-modules",
    ];
    meta["version"] != 2
        || implicit.iter().any(|field| {
            meta[field]
                .as_object()
                .is_some_and(|object| !object.is_empty())
        })
}

fn compile_gjs(source: &str) -> Compiled {
    Compiled {
        source: imports(source),
        typescript: false,
    }
}

fn compile_gts(source: &str) -> Compiled {
    Compiled {
        source: imports(source),
        typescript: true,
    }
}

/// The `import` statements and reexports of a source, outside comments, strings and
/// `<template>` tags; the rest blanked.
fn imports(source: &str) -> String {
    let statements = Regex::new(
        r#"(?s)//[^\n]*|/\*.*?\*/|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`|<template>.*?</template>|\bimport\s*\(\s*['"][^'"]+['"]\s*\)[ \t]*;?|\bimport\b[^;'"()]*?['"][^'"]+['"][ \t]*;?|\bexport\s+(?:type\s+)?(?:\*(?:\s+as\s+[\w$]+)?|\{[^}]*\})\s*from\s*['"][^'"]+['"][ \t]*;?"#,
    )
    .expect("the pattern compiles");
    let ranges: Vec<_> = statements
        .find_iter(source)
        .filter(|found| {
            found.as_str().starts_with("import") || found.as_str().starts_with("export")
        })
        .map(|found| found.range())
        .collect();
    keep(source, &ranges)
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::imports;
    use serde_json::json;

    #[test]
    fn a_template_tag_file_is_its_imports() {
        let source = "import A from \"a\"; import G from \"g\";\n// import B from \"b\";\nexport { c } from './c';\n\
                      const s = \"import d from 'd'\";\nexport default <template>import e from \"e\"</template>;\n\
                      import('./f');\n";
        let compiled = imports(source);
        let kept: Vec<&str> = compiled.split_whitespace().collect();
        assert_eq!(
            kept,
            [
                "import",
                "A",
                "from",
                "\"a\";",
                "import",
                "G",
                "from",
                "\"g\";",
                "export",
                "{",
                "c",
                "}",
                "from",
                "'./c';",
                "import('./f');"
            ]
        );
    }

    #[test]
    fn the_app_folder_is_production_and_its_modules_are_named_after_the_package() {
        let dir = project(&[
            ("lib/my-engine/package.json", r#"{ "name": "my-engine" }"#),
            ("lib/no-name/package.json", "{}"),
            (
                "node_modules/classic/package.json",
                r#"{ "keywords": ["ember-addon"] }"#,
            ),
            (
                "node_modules/v2-plain/package.json",
                r#"{ "keywords": ["ember-addon"], "ember-addon": { "version": 2, "app-js": {} } }"#,
            ),
            (
                "node_modules/v2-app/package.json",
                r#"{ "keywords": ["ember-addon"], "ember-addon": { "version": 2, "app-js": { "./x.js": "./y.js" } } }"#,
            ),
            ("node_modules/lodash/package.json", "{}"),
        ]);
        let manifest = json!({
            "name": "my-app",
            "ember-addon": { "main": "./index.js", "paths": ["lib/my-engine", "lib/no-name"] },
        });
        let packages = declared(&[
            "ember-source",
            "@glimmer/component",
            "ember-auto-import",
            "classic",
            "v2-plain",
            "v2-app",
            "lodash",
        ]);
        let found = setup(dir.path(), &packages, &manifest);
        let resolve = |name: &str| found.aliases.iter().find_map(|alias| alias.apply(name));
        assert_eq!(
            resolve("my-engine/x").as_deref(),
            Some("./lib/my-engine/addon/x")
        );
        assert_eq!(
            resolve("my-app/tests/helper").as_deref(),
            Some("./tests/helper")
        );
        assert_eq!(resolve("my-app/utils/x").as_deref(), Some("./app/utils/x"));
        assert_eq!(resolve("@ember/service").as_deref(), Some("virtual:ember"));
        assert_eq!(resolve("@glimmer/component"), None);
        assert!(found.production.contains(&"index.js".to_string()));
        assert!(
            found
                .production
                .contains(&"addon/**/*.{js,ts,gjs,gts}".to_string())
        );
        assert!(found.tests.contains(&"lib/my-engine/index.js".to_string()));
        assert!(
            found
                .tests
                .contains(&"ember-cli-build.{js,cjs,mjs}".to_string())
        );
        assert!(found.production_packages.is_empty());
        assert_eq!(
            found.packages,
            declared(&["classic", "ember-source", "v2-app", "webpack"])
        );
        assert!(found.compilers.contains_key("gjs"));
        assert!(found.compilers["gts"].0("").typescript);
        assert!(!found.compilers["gjs"].0("").typescript);
    }

    #[test]
    fn an_addon_has_a_dummy_app() {
        let dir = project(&[]);
        let manifest = json!({
            "name": "my-addon",
            "keywords": ["ember-addon"],
            "dependencies": { "ember-source": "*" },
        });
        let found = setup(dir.path(), &declared(&["ember-source"]), &manifest);
        assert_eq!(found.production_packages, declared(&["ember-source"]));
        let resolve = |name: &str| found.aliases.iter().find_map(|alias| alias.apply(name));
        assert_eq!(resolve("dummy/tests/x").as_deref(), Some("./tests/x"));
        assert_eq!(
            resolve("dummy/app").as_deref(),
            Some("./tests/dummy/app/app")
        );
        assert!(
            found
                .production
                .contains(&"app/**/*.{js,ts,gjs,gts}".to_string())
        );
        let manifest = json!({ "name": "vite-app", "exports": { "./*": "./app/*" } });
        let found = setup(dir.path(), &declared(&["ember-cli"]), &manifest);
        let resolve = |name: &str| found.aliases.iter().find_map(|alias| alias.apply(name));
        assert_eq!(resolve("vite-app/x"), None);
        let found = setup(dir.path(), &declared(&["ember-cli"]), &json!({}));
        assert_eq!(found.aliases.len(), super::PROVIDED.len());
        let manifest = json!({ "peerDependencies": { "ember-source": "*" } });
        let found = setup(dir.path(), &declared(&[]), &manifest);
        assert!(found.compilers.contains_key("gts"));
    }

    #[test]
    fn a_template_tag_module_is_found_without_its_extension() {
        let dir = project(&[
            ("app/components/greeting.gjs", ""),
            ("app/components/card.gts", ""),
            ("app/utils/x.js", ""),
            ("README.md", ""),
        ]);
        let manifest = json!({ "name": "my-app" });
        let found = setup(dir.path(), &declared(&["ember-source"]), &manifest);
        let resolve = |name: &str| found.aliases.iter().find_map(|alias| alias.apply(name));
        assert_eq!(
            resolve("my-app/components/greeting").as_deref(),
            Some("./app/components/greeting.gjs")
        );
        assert_eq!(
            resolve("my-app/components/card").as_deref(),
            Some("./app/components/card.gts")
        );
        assert_eq!(resolve("my-app/utils/x").as_deref(), Some("./app/utils/x"));
    }
}
