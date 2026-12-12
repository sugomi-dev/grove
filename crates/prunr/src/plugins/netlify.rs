//! Netlify: the files of its functions folder (`netlify/functions`, or `functions.directory` in
//! `netlify.toml`) and of its edge functions folder are production entries the platform calls.
//! `netlify.toml` also names the build plugins (packages or local folders), the packages the
//! functions load without bundling them (`external_node_modules`), the files they include and
//! the build command.

use std::path::Path;

use serde_json::Value;

use super::{Context, Contribution, Plugin, names, normalize};

pub struct Netlify;

const CONFIG: &str = "netlify.toml";
const FUNCTIONS: &str = "{js,mjs,cjs,ts,mts,cts}";
const EDGE_FUNCTIONS: &str = "{js,jsx,mjs,mts,ts,tsx}";

/// The packages that enable it, besides its build plugins (`@netlify/plugin-*`).
const PACKAGES: &[&str] = &[
    "netlify-cli",
    "@netlify/functions",
    "@netlify/edge-functions",
];

impl Plugin for Netlify {
    fn name(&self) -> &'static str {
        "netlify-cli"
    }

    fn enabled(&self, context: &Context) -> bool {
        context.declared.iter().any(|package| {
            PACKAGES.contains(&package.as_str()) || package.starts_with("@netlify/plugin-")
        }) || context.root.join(CONFIG).is_file()
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let source = std::fs::read_to_string(context.root.join(CONFIG)).unwrap_or_default();
        let config: Value = toml::from_str(&source).unwrap_or_default();
        let functions = &config["functions"];
        let folder =
            |path: Option<&str>, default: &str| normalize(Path::new(path.unwrap_or(default)));
        let directory = folder(functions["directory"].as_str(), "netlify/functions");
        let edge = folder(
            config["build"]["edge_functions"].as_str(),
            "netlify/edge-functions",
        );
        contribution.production.extend([
            format!("{directory}/**/*.{FUNCTIONS}"),
            format!("{edge}/*.{EDGE_FUNCTIONS}"),
            format!("{edge}/*/index.{EDGE_FUNCTIONS}"),
        ]);
        let included = property(functions, "included_files");
        contribution.production.extend(
            included
                .into_iter()
                .filter(|glob| !glob.starts_with('!'))
                .map(|glob| glob.trim_start_matches("./").to_string()),
        );
        let external = property(functions, "external_node_modules");
        contribution
            .production_packages
            .extend(external.into_iter().map(str::to_string));
        contribution
            .scripts
            .extend(config["build"]["command"].as_str().map(str::to_string));
        let plugins = config["plugins"].as_array().into_iter().flatten();
        for package in plugins.filter_map(|plugin| plugin["package"].as_str()) {
            // A local plugin is a folder, written from the base directory (`/plugins/x`).
            match package.strip_prefix('/') {
                Some(path) => contribution.reference(&format!("./{path}")),
                None => contribution.reference(package),
            }
        }
    }
}

/// The values of a property of the functions' settings, for all of them and for those that match
/// a name (`[functions."api-*"]`).
fn property<'a>(functions: &'a Value, key: &str) -> Vec<&'a str> {
    let mut found = names(&functions[key]);
    for settings in functions.as_object().into_iter().flat_map(|f| f.values()) {
        if settings.is_object() {
            found.extend(names(&settings[key]));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn functions_edge_functions_plugins_and_the_build_command_are_read() {
        let dir = project(&[
            (
                "netlify.toml",
                "[build]\n  command = \"npm run build\"\n  edge_functions = \"./edge/\"\n\n\
                 [functions]\n  directory = \"api\"\n  included_files = [\"files/**\", \"!files/x\"]\n\
                 [functions.\"heavy-*\"]\n  external_node_modules = [\"sharp\"]\n\n\
                 [[plugins]]\n  package = \"@netlify/plugin-lighthouse\"\n\
                 [[plugins]]\n  package = \"/plugins/local\"\n[[plugins]]\n  inputs = {}\n",
            ),
            ("plugins/local/index.js", ""),
        ]);
        let found = setup(dir.path(), &declared(&[]), &json!({}));
        assert_eq!(
            found.production,
            strings(&[
                "api/**/*.{js,mjs,cjs,ts,mts,cts}",
                "edge/*.{js,jsx,mjs,mts,ts,tsx}",
                "edge/*/index.{js,jsx,mjs,mts,ts,tsx}",
                "files/**",
            ])
        );
        assert_eq!(found.production_packages, declared(&["sharp"]));
        assert_eq!(found.scripts, strings(&["npm run build"]));
        assert_eq!(found.packages, declared(&["@netlify/plugin-lighthouse"]));
        assert_eq!(found.files, strings(&["./plugins/local"]));
    }

    #[test]
    fn without_a_config_the_default_folders_are_entries() {
        let dir = project(&[]);
        let found = setup(
            dir.path(),
            &declared(&["@netlify/plugin-nextjs"]),
            &json!({}),
        );
        assert_eq!(
            found.production,
            strings(&[
                "netlify/functions/**/*.{js,mjs,cjs,ts,mts,cts}",
                "netlify/edge-functions/*.{js,jsx,mjs,mts,ts,tsx}",
                "netlify/edge-functions/*/index.{js,jsx,mjs,mts,ts,tsx}",
            ])
        );
        let found = setup(dir.path(), &declared(&["@netlify/functions"]), &json!({}));
        assert_eq!(found.production.len(), 3);
    }
}
