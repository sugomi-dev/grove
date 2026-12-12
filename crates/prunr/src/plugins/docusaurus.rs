//! Docusaurus: the config (`docusaurus.config.*`), the sidebars, the pages (`src/pages/**`) and
//! the swizzled theme components (`src/theme/**`) are production entries. The `presets`,
//! `plugins` and `themes` of the config name packages by a short name (`classic` is
//! `@docusaurus/preset-classic`, `sass` is `docusaurus-plugin-sass`), and a local plugin
//! (`./src/plugins/x`) is an entry too. `@site/...` starts at the root; `@theme/...`,
//! `@generated/...` and the client API (`@docusaurus/Link`, `@docusaurus/useBaseUrl`...) are
//! modules Docusaurus provides.

use std::path::Path;

use super::{CONFIG_EXTENSIONS, Context, Contribution, Plugin, names, source_file};

pub struct Docusaurus;

/// What Docusaurus loads by convention.
const ENTRIES: &[&str] = &[
    "docusaurus.config.*",
    "sidebars.*",
    "src/pages/**",
    "src/theme/**",
];

/// The modules Docusaurus provides, which no package or file holds.
const VIRTUAL: &[&str] = &["@theme", "@theme-original", "@theme-init", "@generated"];

impl Plugin for Docusaurus {
    fn name(&self) -> &'static str {
        "@docusaurus/core"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        contribution
            .production
            .extend(ENTRIES.iter().map(|glob| glob.to_string()));
        contribution
            .production_packages
            .extend(["react-dom", "@mdx-js/react"].map(String::from));
        contribution
            .packages
            .insert("@docusaurus/module-type-aliases".into());
        contribution.alias("@site", "./");
        for name in VIRTUAL {
            contribution.alias(name, "virtual:docusaurus");
        }
        contribution.alias_regex(
            r"^@docusaurus/([A-Z]\w*|use[A-Z]\w*|router|renderRoutes|constants|isInternalUrl)$",
            "@docusaurus/core",
        );
        let config = CONFIG_EXTENSIONS.iter().find_map(|extension| {
            let name = format!("docusaurus.config.{extension}");
            let source = std::fs::read_to_string(context.root.join(&name)).ok()?;
            super::static_config(&source, Path::new(&name))
        });
        let config = config.unwrap_or_default();
        for kind in ["preset", "plugin", "theme"] {
            for name in names(&config[format!("{kind}s")]) {
                if name.starts_with(['.', '/']) {
                    let file = source_file(context.root, name)
                        .or_else(|| source_file(context.root, &format!("{name}/index")));
                    contribution.production.extend(file);
                } else {
                    let package = expand(name, kind, context);
                    contribution.production_packages.insert(package);
                }
            }
        }
    }
}

/// The package a preset, plugin or theme name stands for: the first of its expansions the
/// project declares, else the first (`classic` is `@docusaurus/preset-classic`, `@acme/x` is
/// `@acme/x` or `@acme/docusaurus-plugin-x`, `@acme` is `@acme/docusaurus-plugin`).
fn expand(name: &str, kind: &str, context: &Context) -> String {
    let candidates = match name.strip_prefix('@').map(|n| n.split_once('/')) {
        Some(None) => vec![format!("{name}/docusaurus-{kind}")],
        Some(Some((scope, rest))) => vec![
            sugomi_core::resolve::package_name(name).to_string(),
            format!("@{scope}/docusaurus-{kind}-{rest}"),
        ],
        None if name.starts_with("docusaurus-") => vec![name.to_string()],
        None => vec![
            format!("@docusaurus/{kind}-{name}"),
            format!("docusaurus-{kind}-{name}"),
            name.to_string(),
        ],
    };
    candidates
        .iter()
        .find(|candidate| context.declared.contains(*candidate))
        .unwrap_or(&candidates[0])
        .clone()
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn pages_theme_config_and_the_presets_plugins_and_themes_it_names() {
        let dir = project(&[
            (
                "docusaurus.config.ts",
                r#"import type { Config } from "@docusaurus/types";
                   const config: Config = {
                       presets: [["classic", { docs: { sidebarPath: "./sidebars.ts" } }]],
                       plugins: ["sass", "@acme/search", "@acme", "@docusaurus/plugin-ideal-image", "./src/plugins/analytics", "./gone"],
                       themes: ["mermaid", ["@acme/theme-x", {}]]
                   };
                   export default config;"#,
            ),
            ("src/plugins/analytics/index.js", ""),
        ]);
        let packages = declared(&["@docusaurus/core", "@acme/docusaurus-plugin-search"]);
        let found = setup(dir.path(), &packages, &json!({}));
        assert_eq!(
            found.production,
            strings(&[
                "docusaurus.config.*",
                "sidebars.*",
                "src/pages/**",
                "src/theme/**",
                "src/plugins/analytics/index.js",
            ])
        );
        assert_eq!(
            found.production_packages,
            declared(&[
                "@acme/docusaurus-plugin",
                "@acme/docusaurus-plugin-search",
                "@acme/theme-x",
                "@docusaurus/plugin-ideal-image",
                "@docusaurus/plugin-sass",
                "@docusaurus/preset-classic",
                "@docusaurus/theme-mermaid",
                "@mdx-js/react",
                "react-dom",
            ])
        );
        assert_eq!(
            found.packages,
            declared(&["@docusaurus/module-type-aliases"])
        );
    }

    #[test]
    fn the_names_docusaurus_provides_are_resolved_or_virtual() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["@docusaurus/core"]), &json!({}));
        let resolve = |name: &str| found.aliases.iter().find_map(|alias| alias.apply(name));
        assert_eq!(resolve("@site/src/x").as_deref(), Some("./src/x"));
        assert_eq!(
            resolve("@theme/Layout").as_deref(),
            Some("virtual:docusaurus/Layout")
        );
        assert_eq!(
            resolve("@theme-original/Footer").as_deref(),
            Some("virtual:docusaurus/Footer")
        );
        assert_eq!(
            resolve("@generated/site").as_deref(),
            Some("virtual:docusaurus/site")
        );
        assert_eq!(
            resolve("@docusaurus/Link").as_deref(),
            Some("@docusaurus/core")
        );
        assert_eq!(
            resolve("@docusaurus/useBaseUrl").as_deref(),
            Some("@docusaurus/core")
        );
        assert_eq!(
            resolve("@docusaurus/router").as_deref(),
            Some("@docusaurus/core")
        );
        assert_eq!(resolve("@docusaurus/theme-common"), None);
        assert!(found.production_packages.contains("react-dom"));
    }
}
