//! Payload CMS: the import map of its admin panel (`admin.importMap.importMapFile` in
//! `payload.config.*`, else `app/(payload)<admin route>/importMap.js`) is generated and loaded by
//! the panel, its migrations are loaded by the CLI, and `payload-types.ts` is generated for the
//! compiler: all production entries. So is the configuration, which the application loads.

use std::path::Path;

use super::{Context, Contribution, Plugin, static_config};

pub struct Payload;

/// Its configuration files, in the order Payload looks for them.
const CONFIGS: &[&str] = &[
    "payload.config.ts",
    "payload.config.js",
    "src/payload.config.ts",
    "src/payload.config.js",
];

/// The files Payload generates or loads by convention, and its configuration.
const GENERATED: &[&str] = &[
    "payload.config.{js,ts}",
    "src/payload.config.{js,ts}",
    "migrations/**",
    "src/migrations/**",
    "payload-types.ts",
    "src/payload-types.ts",
];

impl Plugin for Payload {
    fn name(&self) -> &'static str {
        "payload"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        contribution
            .production
            .extend(GENERATED.iter().map(|glob| glob.to_string()));
        let config = CONFIGS
            .iter()
            .find_map(|name| {
                let source = std::fs::read_to_string(context.root.join(name)).ok()?;
                static_config(&source, Path::new(name))
            })
            .unwrap_or_default();
        if let Some(file) = config["admin"]["importMap"]["importMapFile"].as_str() {
            let file = file.trim_start_matches("./").to_string();
            contribution.production.push(file);
            return;
        }
        let admin = config["routes"]["admin"].as_str().unwrap_or("/admin");
        for base in ["", "src/"] {
            contribution
                .production
                .push(format!("{base}app/(payload){admin}/importMap.js"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_import_map_migrations_and_generated_types_are_entries() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["payload"]), &json!({}));
        assert_eq!(
            found.production[6..],
            strings(&[
                "app/(payload)/admin/importMap.js",
                "src/app/(payload)/admin/importMap.js",
            ])
        );
        let dir = project(&[(
            "src/payload.config.ts",
            r#"export default buildConfig({ routes: { admin: "/cms" } });"#,
        )]);
        let found = setup(dir.path(), &declared(&["payload"]), &json!({}));
        assert_eq!(found.production[..6], strings(super::GENERATED));
        assert_eq!(
            found.production[6..],
            strings(&[
                "app/(payload)/cms/importMap.js",
                "src/app/(payload)/cms/importMap.js",
            ])
        );
        let dir = project(&[(
            "payload.config.js",
            r#"module.exports = { admin: { importMap: { importMapFile: "./admin/map.js" } } };"#,
        )]);
        let found = setup(dir.path(), &declared(&["payload"]), &json!({}));
        assert_eq!(found.production[6..], strings(&["admin/map.js"]));
    }
}
