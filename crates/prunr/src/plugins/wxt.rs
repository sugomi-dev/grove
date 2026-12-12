//! WXT: each file of the entrypoints folder (`entrypoints/`, or the `entrypointsDir` under the
//! `srcDir` of `wxt.config.*`) is an entry of the extension, and the `modules` of the config
//! (tool code) are used.

use std::path::Path;

use super::{Context, Contribution, Plugin, names};

pub struct Wxt;

impl Plugin for Wxt {
    fn name(&self) -> &'static str {
        "wxt"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let config = contribution
            .config_file(context.root, &["wxt.config"])
            .unwrap_or_default();
        for module in names(&config["modules"]) {
            contribution.reference(module);
        }
        let source = config["srcDir"].as_str().unwrap_or(".");
        let entrypoints = config["entrypointsDir"].as_str().unwrap_or("entrypoints");
        let folder = super::normalize(&Path::new(source).join(entrypoints));
        contribution.production.push(format!("{folder}/**/*"));
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_entrypoints_are_entries_and_the_modules_are_used() {
        let dir = project(&[(
            "wxt.config.ts",
            r#"export default defineConfig({ srcDir: "src", entrypointsDir: "entries", modules: ["@wxt-dev/module-vue"] });"#,
        )]);
        let found = setup(dir.path(), &declared(&["wxt"]), &json!({}));
        assert_eq!(found.production, strings(&["src/entries/**/*"]));
        assert_eq!(found.packages, declared(&["@wxt-dev/module-vue"]));
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["wxt"]), &json!({}));
        assert_eq!(found.production, strings(&["entrypoints/**/*"]));
    }
}
