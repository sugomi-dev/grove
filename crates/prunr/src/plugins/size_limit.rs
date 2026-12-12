//! size-limit: its configuration (`.size-limit.json`, `.size-limit.js`..., `size-limit.config.*`
//! or the `size-limit` key of `package.json`) is a tool file, and its plugins and presets (every
//! `@size-limit/*` package the project declares) are used: size-limit loads them on its own.

use super::tools::{BASE, Tool};
use super::{Context, Contribution, Plugin};

pub struct SizeLimit;

const CONFIG: Tool = Tool {
    name: "size-limit",
    configs: &[
        ".size-limit",
        ".size-limit.json",
        ".size-limit.js",
        ".size-limit.cjs",
        ".size-limit.mjs",
        ".size-limit.ts",
        ".size-limit.cts",
        ".size-limit.mts",
        "size-limit.config.js",
        "size-limit.config.cjs",
        "size-limit.config.mjs",
        "size-limit.config.ts",
        "size-limit.config.cts",
        "size-limit.config.mts",
    ],
    manifest_key: "size-limit",
    ..BASE
};

impl Plugin for SizeLimit {
    fn name(&self) -> &'static str {
        "size-limit"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        CONFIG.contribute(context, contribution);
        let declared = context.declared.iter();
        let plugins = declared.filter(|package| package.starts_with("@size-limit/"));
        contribution.packages.extend(plugins.cloned());
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_config_and_the_plugins_the_project_declares_are_used() {
        let dir = project(&[(".size-limit.cjs", "module.exports = [];")]);
        let packages = declared(&["size-limit", "@size-limit/file", "@size-limit/esbuild", "x"]);
        let found = setup(dir.path(), &packages, &json!({}));
        assert_eq!(
            found.packages,
            declared(&["@size-limit/esbuild", "@size-limit/file", "size-limit"])
        );
        assert_eq!(found.files, strings(&["./.size-limit.cjs"]));
    }
}
