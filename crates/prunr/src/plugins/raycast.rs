//! Raycast: each command its `package.json` declares is `src/<name>`, and each AI tool is
//! `src/tools/<name>`, production entries Raycast runs by name.

use super::{Context, Contribution, Plugin};

pub struct Raycast;

impl Plugin for Raycast {
    fn name(&self) -> &'static str {
        "@raycast/api"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        for (key, folder) in [("commands", "src"), ("tools", "src/tools")] {
            let items = context.manifest[key].as_array().into_iter().flatten();
            for name in items.filter_map(|item| item["name"].as_str()) {
                contribution
                    .production
                    .push(format!("{folder}/{name}.{{js,jsx,ts,tsx}}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn commands_and_tools_are_entries_by_name() {
        let dir = project(&[]);
        let manifest = json!({
            "commands": [{ "name": "search" }, { "title": "nameless" }],
            "tools": [{ "name": "lookup" }]
        });
        let found = setup(dir.path(), &declared(&["@raycast/api"]), &manifest);
        assert_eq!(
            found.production,
            strings(&[
                "src/search.{js,jsx,ts,tsx}",
                "src/tools/lookup.{js,jsx,ts,tsx}"
            ])
        );
    }
}
