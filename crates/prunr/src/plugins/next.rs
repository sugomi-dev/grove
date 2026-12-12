//! Next.js: its routes are entries by convention, and it loads React without an `import`.
//!
//! An entry's exports are its interface, so what Next.js reads from a route (`default`,
//! `getServerSideProps`, `metadata`, `generateStaticParams`, `GET`...) is never reported.
//!
//! With next-intl, `i18n/request.*` (which its plugin loads) is an entry. With `@next/mdx`,
//! `mdx-components.*` is an entry, and the remark, rehype and recma plugins its options name in
//! `next.config.*` (the names Turbopack needs as strings), and the `providerImportSource`, count
//! as used.

use std::path::Path;

use super::{CONFIG_EXTENSIONS, Context, Contribution, Plugin, names};

pub struct Next;

/// The files of the app router Next.js loads by name.
const APP_FILES: &str = "page,layout,route,loading,error,global-error,not-found,template,\
default,opengraph-image,twitter-image,icon,apple-icon,sitemap,robots,manifest";

/// The files at the root of the project (or of `src/`) Next.js loads by name. `proxy` is
/// `middleware`'s name since Next.js 16.
const ROOT_FILES: &[&str] = &[
    "middleware",
    "proxy",
    "instrumentation",
    "instrumentation-client",
];

/// The options of `@next/mdx` that name plugins.
const MDX_PLUGINS: &[&str] = &["remarkPlugins", "rehypePlugins", "recmaPlugins"];

impl Plugin for Next {
    fn name(&self) -> &'static str {
        "next"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let mut root_files = ROOT_FILES.to_vec();
        if context.declared.contains("next-intl") {
            root_files.push("i18n/request");
        }
        if context.declared.contains("@next/mdx") {
            root_files.push("mdx-components");
            mdx_plugins(context.root, contribution);
        }
        for base in ["", "src/"] {
            contribution.production.push(format!("{base}pages/**"));
            contribution
                .production
                .push(format!("{base}app/**/{{{APP_FILES}}}.*"));
            for file in &root_files {
                contribution.production.push(format!("{base}{file}.*"));
            }
        }
        contribution.production.push("next.config.*".into());
        for package in ["react", "react-dom"] {
            contribution.production_packages.insert(package.into());
        }
    }
}

/// The packages the options of `@next/mdx` in `next.config.*` name.
fn mdx_plugins(root: &Path, contribution: &mut Contribution) {
    let Some((source, name)) = CONFIG_EXTENSIONS.iter().find_map(|extension| {
        let name = format!("next.config.{extension}");
        Some((std::fs::read_to_string(root.join(&name)).ok()?, name))
    }) else {
        return;
    };
    for options in super::static_config::imported_calls(&source, Path::new(&name), "@next/mdx") {
        let options = &options["options"];
        let plugins = MDX_PLUGINS.iter().flat_map(|key| names(&options[*key]));
        let provider = options["providerImportSource"].as_str();
        for name in plugins.chain(provider) {
            if !name.starts_with(['.', '/']) {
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
    fn routes_pages_and_root_files_are_production_entries() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["next"]), &json!({}));
        for glob in [
            "pages/**",
            "src/pages/**",
            "middleware.*",
            "proxy.*",
            "src/proxy.*",
            "src/instrumentation.*",
            "next.config.*",
        ] {
            assert!(found.production.contains(&glob.to_string()), "{glob}");
        }
        assert!(
            found
                .production
                .iter()
                .any(|glob| glob.starts_with("app/**/{page,"))
        );
        assert!(!found.production.iter().any(|glob| glob.contains("i18n")));
        assert_eq!(found.production_packages, declared(&["react", "react-dom"]));
        assert!(found.tests.is_empty() && found.files.is_empty());
    }

    #[test]
    fn next_intl_requests_mdx_components_and_the_mdx_plugins_are_used() {
        let dir = project(&[(
            "next.config.ts",
            r#"import createMDX from "@next/mdx";
               export default createMDX({ options: {
                   remarkPlugins: ["remark-gfm", ["remark-toc/x", {}]],
                   rehypePlugins: [["./local-plugin.js"]],
                   providerImportSource: "@mdx-js/react",
               } })({});"#,
        )]);
        let found = setup(
            dir.path(),
            &declared(&["next", "next-intl", "@next/mdx"]),
            &json!({}),
        );
        for glob in [
            "i18n/request.*",
            "src/i18n/request.*",
            "mdx-components.*",
            "src/mdx-components.*",
        ] {
            assert!(found.production.contains(&glob.to_string()), "{glob}");
        }
        assert_eq!(
            found.production_packages,
            declared(&[
                "@mdx-js/react",
                "react",
                "react-dom",
                "remark-gfm",
                "remark-toc"
            ])
        );
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["next", "@next/mdx"]), &json!({}));
        assert_eq!(found.production_packages, declared(&["react", "react-dom"]));
    }
}
