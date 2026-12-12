//! Fumadocs: `source.config.*` is tool code that fumadocs-mdx reads to build the content, and
//! the pages in `content/` are production entries, which the app loads through the `.source`
//! folder fumadocs-mdx generates. What it generates imports `fumadocs-mdx` itself, so the package
//! is used in production.

use super::{Context, Contribution, Plugin};

pub struct Fumadocs;

/// The packages of Fumadocs, any of which enables it.
const PACKAGES: &[&str] = &["fumadocs-mdx", "fumadocs-core", "fumadocs-ui"];

impl Plugin for Fumadocs {
    fn name(&self) -> &'static str {
        PACKAGES[0]
    }

    fn enabled(&self, context: &Context) -> bool {
        PACKAGES.iter().any(|name| context.declared.contains(*name))
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        for extension in ["ts", "js", "mjs"] {
            contribution.read(context.root, &format!("source.config.{extension}"));
        }
        contribution.production.push("content/**/*.mdx".into());
        if context.declared.contains(self.name()) {
            contribution.production_packages.insert(self.name().into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_source_config_and_the_content_pages_are_used() {
        let dir = project(&[("source.config.ts", "export const docs = {};")]);
        let found = setup(dir.path(), &declared(&["fumadocs-mdx"]), &json!({}));
        assert_eq!(found.files, strings(&["./source.config.ts"]));
        assert_eq!(found.production, strings(&["content/**/*.mdx"]));
        assert_eq!(found.production_packages, declared(&["fumadocs-mdx"]));
        let found = setup(dir.path(), &declared(&["fumadocs-core"]), &json!({}));
        assert!(found.production_packages.is_empty());
    }
}
