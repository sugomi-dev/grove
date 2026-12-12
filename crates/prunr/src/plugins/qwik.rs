//! Qwik (`@builder.io/qwik`): `root.tsx` and the `entry.*.tsx` files of the source folder (the
//! `srcDir` of `qwikVite()`, `src/` by default) are production entries, `entry.dev.tsx` is the
//! development one, and with Qwik City every route (in the `routesDir` of `qwikCity()`,
//! `src/routes/` by default) is an entry and `.mdx` files are modules. `@qwik-city-plan`,
//! `@qwik-client-manifest` and `@qwik-city-sw-register` are modules the build generates.

use std::path::Path;

use super::compile::Compiler;
use super::{Context, Contribution, Plugin, vite};

pub struct Qwik;

impl Plugin for Qwik {
    fn name(&self) -> &'static str {
        "@builder.io/qwik"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let folders = |function: &str, key: &str| -> Vec<String> {
            let options = vite::plugin_options(context.root, |source, name| {
                source.starts_with("@builder.io/qwik") && name == function
            });
            options
                .iter()
                .filter_map(|options| options[key].as_str())
                .map(|dir| super::normalize(Path::new(dir)))
                .collect()
        };
        let source = folders("qwikVite", "srcDir")
            .pop()
            .unwrap_or_else(|| "src".to_string());
        let mut routes = folders("qwikCity", "routesDir");
        if routes.is_empty() {
            routes.push(format!("{source}/routes"));
        }
        contribution.tests.push(format!("{source}/entry.dev.tsx"));
        contribution.production.extend([
            format!("{source}/root.tsx"),
            format!("{source}/entry.*.tsx"),
        ]);
        for dir in routes {
            contribution
                .production
                .push(format!("{dir}/**/*.{{tsx,ts,md,mdx}}"));
        }
        for name in [
            "@qwik-city-plan",
            "@qwik-city-sw-register",
            "@qwik-client-manifest",
        ] {
            contribution.alias(name, "virtual:qwik");
        }
        if context.declared.contains("@builder.io/qwik-city") {
            contribution
                .compilers
                .insert("mdx".to_string(), Compiler(super::mdx::compile));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_source_and_routes_folders_come_from_the_vite_plugins() {
        let dir = project(&[(
            "vite.config.ts",
            r#"import { qwikVite } from "@builder.io/qwik/optimizer";
               import { qwikCity } from "@builder.io/qwik-city/vite";
               export default { plugins: [qwikCity({ routesDir: "./app/pages/" }), qwikVite({ srcDir: "app" })] };"#,
        )]);
        let packages = declared(&["@builder.io/qwik", "@builder.io/qwik-city"]);
        let found = setup(dir.path(), &packages, &json!({}));
        assert_eq!(found.tests, strings(&["app/entry.dev.tsx"]));
        assert_eq!(
            found.production,
            strings(&[
                "app/root.tsx",
                "app/entry.*.tsx",
                "app/pages/**/*.{tsx,ts,md,mdx}"
            ])
        );
        assert!(found.compilers.contains_key("mdx"));
        let resolve = |name: &str| found.aliases.iter().find_map(|alias| alias.apply(name));
        assert_eq!(
            resolve("@qwik-client-manifest").as_deref(),
            Some("virtual:qwik")
        );
    }

    #[test]
    fn without_options_the_source_is_src() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["@builder.io/qwik"]), &json!({}));
        assert!(
            found
                .production
                .contains(&"src/routes/**/*.{tsx,ts,md,mdx}".to_string())
        );
        assert!(found.compilers.is_empty());
    }
}
