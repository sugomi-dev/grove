//! Gatsby: its API files (`gatsby-config`, `gatsby-node`, `gatsby-browser`, `gatsby-ssr`), the
//! pages, the templates, the functions (`src/api/**`) and `src/html.*` are production entries. The
//! `plugins` of `gatsby-config` name packages (`"gatsby-plugin-image"`, or `{ resolve: ... }`),
//! or a local plugin in `plugins/<name>/`, whose API files are entries too.

use std::path::Path;

use serde_json::Value;

use super::{CONFIG_EXTENSIONS, Context, Contribution, Plugin};

pub struct Gatsby;

/// What Gatsby loads by convention.
const ENTRIES: &[&str] = &[
    "gatsby-config.*",
    "gatsby-node.*",
    "gatsby-browser.*",
    "gatsby-ssr.*",
    "src/pages/**",
    "src/templates/**",
    "src/api/**",
    "src/html.*",
];

impl Plugin for Gatsby {
    fn name(&self) -> &'static str {
        "gatsby"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        contribution
            .production
            .extend(ENTRIES.iter().map(|glob| glob.to_string()));
        contribution.production_packages.insert("react-dom".into());
        let config = CONFIG_EXTENSIONS.iter().find_map(|extension| {
            let name = format!("gatsby-config.{extension}");
            let source = std::fs::read_to_string(context.root.join(&name)).ok()?;
            super::static_config(&source, Path::new(&name))
        });
        let Some(Value::Array(plugins)) = config.map(|config| config["plugins"].clone()) else {
            return;
        };
        for plugin in &plugins {
            let Some(name) = plugin.as_str().or_else(|| plugin["resolve"].as_str()) else {
                continue;
            };
            let local = format!("plugins/{name}");
            if context.root.join(&local).is_dir() {
                contribution.production.push(format!("{local}/gatsby-*"));
            } else {
                let package = sugomi_core::resolve::package_name(name).to_string();
                contribution.production_packages.insert(package);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn api_files_pages_templates_and_the_plugins_of_the_config() {
        let dir = project(&[
            (
                "gatsby-config.ts",
                r#"import type { GatsbyConfig } from "gatsby";
                   const config: GatsbyConfig = { plugins: [
                       "gatsby-plugin-image",
                       { resolve: "gatsby-source-filesystem", options: { path: "./content" } },
                       "local-plugin",
                       { options: {} }
                   ] };
                   export default config;"#,
            ),
            ("plugins/local-plugin/gatsby-node.js", ""),
        ]);
        let found = setup(dir.path(), &declared(&["gatsby"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&[
                "gatsby-config.*",
                "gatsby-node.*",
                "gatsby-browser.*",
                "gatsby-ssr.*",
                "src/pages/**",
                "src/templates/**",
                "src/api/**",
                "src/html.*",
                "plugins/local-plugin/gatsby-*",
            ])
        );
        assert_eq!(
            found.production_packages,
            declared(&[
                "gatsby-plugin-image",
                "gatsby-source-filesystem",
                "react-dom"
            ])
        );
    }

    #[test]
    fn without_a_config_only_the_conventions() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["gatsby"]), &json!({}));
        assert_eq!(found.production.len(), 8);
        assert_eq!(found.production_packages, declared(&["react-dom"]));
    }
}
