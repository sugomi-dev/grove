//! Rspress: `rspress.config.*` is tool code; the pages of the docs folder (its `root`, `docs/` by
//! default, without the `_`-prefixed files, which are not routes) and the custom theme
//! (`theme/index.*`, which `@theme` names) are production entries, and so are the components
//! and search hooks the config adds to every page. Its runtime renders them with `react-dom`.

use std::path::Path;

use serde_json::Value;

use super::{Context, Contribution, Plugin, names, normalize, source_file};

pub struct Rspress;

const CONFIGS: &[&str] = &[
    "rspress.config.ts",
    "rspress.config.js",
    "rspress.config.mjs",
    "rspress.config.mts",
    "rspress.config.cjs",
    "rspress.config.cts",
];

/// The extensions of the pages by default (`.md` pages are not modules).
const EXTENSIONS: &[&str] = &["js", "jsx", "ts", "tsx", "mdx"];

impl Plugin for Rspress {
    fn name(&self) -> &'static str {
        "@rspress/core"
    }

    fn enabled(&self, context: &Context) -> bool {
        ["@rspress/core", "rspress"]
            .iter()
            .any(|name| context.declared.contains(*name))
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let config = CONFIGS
            .iter()
            .find_map(|name| contribution.read(context.root, name))
            .unwrap_or_default();
        let folder = |key: &str, default: &str| {
            normalize(Path::new(config[key].as_str().unwrap_or(default)))
        };
        let docs = folder("root", "docs");
        let route = &config["route"];
        let listed: Vec<&str> = route["extensions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|extension| extension.trim_start_matches('.'))
            .filter(|extension| *extension != "md")
            .collect();
        let extensions = match route["extensions"].is_array() {
            true => listed,
            false => EXTENSIONS.to_vec(),
        };
        if !extensions.is_empty() {
            let extensions = extensions.join(",");
            let pages = format!("{docs}/**/[!_]*.{{{extensions}}}");
            contribution.production.push(pages);
        }
        for include in names(&route["include"]) {
            let include = normalize(&Path::new(&docs).join(include));
            contribution.production.push(include);
        }
        let theme = folder("themeDir", "theme");
        contribution.production.push(format!("{theme}/index.*"));
        contribution.alias("@theme", &format!("./{theme}"));
        let mut components: Vec<&str> = names(&config["globalUIComponents"]);
        components.extend(names(&config["markdown"]["globalComponents"]));
        components.extend(config["search"]["searchHooks"].as_str());
        for component in components {
            match component.starts_with(['.', '/']) {
                true => contribution
                    .production
                    .extend(source_file(context.root, component)),
                false => {
                    let package = sugomi_core::resolve::package_name(component).to_string();
                    contribution.production_packages.insert(package);
                }
            }
        }
        // Its runtime renders the pages, which import none of these.
        for package in ["react", "react-dom", "@rspress/core", "rspress"] {
            if package.starts_with("react") || context.declared.contains(package) {
                contribution.production_packages.insert(package.into());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_pages_the_theme_and_the_global_components_are_entries() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["rspress"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&["docs/**/[!_]*.{js,jsx,ts,tsx,mdx}", "theme/index.*"])
        );
        assert_eq!(
            found.production_packages,
            declared(&["react", "react-dom", "rspress"])
        );
        assert_eq!(
            found.aliases[0].apply("@theme/Layout").as_deref(),
            Some("./theme/Layout")
        );
        assert_eq!(found.aliases[0].apply("@theme-original"), None);
        let dir = project(&[
            (
                "rspress.config.ts",
                r#"export default {
                    root: "./site/",
                    themeDir: "custom",
                    route: { extensions: [".tsx", ".md"], include: ["extra/**"] },
                    globalUIComponents: [["./src/Banner.tsx", {}], "rspress-plugin-x/Comp"],
                    markdown: { globalComponents: ["./src/Tip"] },
                    search: { searchHooks: "./src/hooks.ts" },
                };"#,
            ),
            ("src/Banner.tsx", ""),
            ("src/Tip.tsx", ""),
            ("src/hooks.ts", ""),
        ]);
        let found = setup(dir.path(), &declared(&["@rspress/core"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&[
                "site/**/[!_]*.{tsx}",
                "site/extra/**",
                "custom/index.*",
                "src/Banner.tsx",
                "src/Tip.tsx",
                "src/hooks.ts",
            ])
        );
        assert_eq!(found.files, strings(&["./rspress.config.ts"]));
        assert!(found.production_packages.contains("rspress-plugin-x"));
        let dir = project(&[(
            "rspress.config.mjs",
            r#"export default { route: { extensions: [".md"] } };"#,
        )]);
        let found = setup(dir.path(), &declared(&["rspress"]), &json!({}));
        assert_eq!(found.production, strings(&["theme/index.*"]));
    }
}
