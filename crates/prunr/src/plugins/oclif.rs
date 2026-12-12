//! oclif: the files under `commands/` (or `src/commands/`) are the commands of the CLI,
//! production entries it finds by name, and the `oclif` key of `package.json` names the plugins
//! it loads: `plugins` in production, `devPlugins` while developing.

use super::{Context, Contribution, Plugin, names};

pub struct Oclif;

impl Plugin for Oclif {
    fn name(&self) -> &'static str {
        "oclif"
    }

    fn enabled(&self, context: &Context) -> bool {
        ["oclif", "@oclif/core"]
            .iter()
            .any(|package| context.declared.contains(*package))
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        for base in ["", "src/"] {
            contribution.production.push(format!(
                "{base}commands/**/*.{{js,mjs,cjs,jsx,ts,tsx,mts,cts}}"
            ));
        }
        let config = &context.manifest["oclif"];
        let plugins = names(&config["plugins"]).into_iter().map(str::to_string);
        contribution.production_packages.extend(plugins);
        let plugins = names(&config["devPlugins"]).into_iter().map(str::to_string);
        contribution.packages.extend(plugins);
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn commands_are_entries_and_plugins_are_used() {
        let dir = project(&[]);
        let manifest = json!({
            "oclif": { "plugins": ["@oclif/plugin-help"], "devPlugins": ["@oclif/plugin-warn"] }
        });
        let found = setup(dir.path(), &declared(&["@oclif/core"]), &manifest);
        assert_eq!(
            found.production,
            strings(&[
                "commands/**/*.{js,mjs,cjs,jsx,ts,tsx,mts,cts}",
                "src/commands/**/*.{js,mjs,cjs,jsx,ts,tsx,mts,cts}",
            ])
        );
        assert_eq!(found.production_packages, declared(&["@oclif/plugin-help"]));
        assert_eq!(found.packages, declared(&["@oclif/plugin-warn"]));
        let found = setup(dir.path(), &declared(&["oclif"]), &json!({}));
        assert_eq!(found.production.len(), 2);
    }
}
