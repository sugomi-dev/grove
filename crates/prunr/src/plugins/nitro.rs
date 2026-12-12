//! Nitro (`nitropack`, `nitro`): the server entry, the API and route handlers, the middleware
//! and the plugins are files Nitro loads by convention, under the `srcDir` of `nitro.config.*`
//! (tool code, which makes the package used in production); the folders of `apiDir` and
//! `routesDir` and the file of `serverEntry` replace the defaults. Its `modules` are used,
//! and `#nitro-internal-*` are modules Nitro generates.

use std::path::Path;

use super::{Context, Contribution, Plugin, names};

pub struct Nitro;

/// The packages of Nitro, any of which enables the plugin.
const PACKAGES: &[&str] = &["nitropack", "nitro"];

impl Plugin for Nitro {
    fn name(&self) -> &'static str {
        PACKAGES[0]
    }

    fn enabled(&self, context: &Context) -> bool {
        PACKAGES.iter().any(|name| context.declared.contains(*name))
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let config = contribution.config_file(context.root, &["nitro.config"]);
        if config.is_some() {
            let declared = PACKAGES
                .iter()
                .filter(|name| context.declared.contains(**name));
            contribution
                .production_packages
                .extend(declared.map(|name| name.to_string()));
        }
        let config = config.unwrap_or_default();
        for module in names(&config["modules"]) {
            contribution.reference(module);
        }
        let source = Path::new(config["srcDir"].as_str().unwrap_or("."));
        let option = |key: &str, default: &str| config[key].as_str().unwrap_or(default).to_string();
        let globs = [
            option("serverEntry", "server.{js,mjs,ts}"),
            format!("{}/**/*.ts", option("apiDir", "api")),
            format!("{}/**/*.ts", option("routesDir", "routes")),
            "middleware/**/*.ts".to_string(),
            "plugins/**/*.ts".to_string(),
        ];
        contribution
            .production
            .push(".nitro/types/*.d.ts".to_string());
        contribution.production.extend(
            globs
                .iter()
                .map(|glob| super::normalize(&source.join(glob))),
        );
        contribution.alias_regex("^#nitro-internal-", "virtual:nitro");
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_handlers_are_under_the_source_folder_and_the_modules_are_used() {
        let dir = project(&[(
            "nitro.config.ts",
            r#"export default defineNitroConfig({
                 srcDir: "./server/", apiDir: "endpoints", serverEntry: "main.ts",
                 modules: ["nitro-module", ["./modules/local", {}]],
               });"#,
        )]);
        let found = setup(dir.path(), &declared(&["nitro"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&[
                ".nitro/types/*.d.ts",
                "server/main.ts",
                "server/endpoints/**/*.ts",
                "server/routes/**/*.ts",
                "server/middleware/**/*.ts",
                "server/plugins/**/*.ts",
            ])
        );
        assert_eq!(found.packages, declared(&["nitro-module"]));
        assert_eq!(found.production_packages, declared(&["nitro"]));
        assert_eq!(
            found.files,
            strings(&["./nitro.config.ts", "./modules/local"])
        );
        let internal = found.aliases[0].apply("#nitro-internal-virtual/x");
        assert_eq!(internal.as_deref(), Some("virtual:nitro"));
    }

    #[test]
    fn without_a_config_the_handlers_are_at_the_root() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["nitropack"]), &json!({}));
        assert_eq!(found.production[1], "server.{js,mjs,ts}");
        assert_eq!(found.production[2], "api/**/*.ts");
        assert!(found.production_packages.is_empty());
    }
}
