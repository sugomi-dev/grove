//! React Cosmos (`react-cosmos`): its fixtures (`*.fixture.*`, `fixture.*` and everything in the
//! `__fixtures__` folders, or the `fixtureFileSuffix` and `fixturesDir` of `cosmos.config.json`)
//! and decorators (`cosmos.decorator.*`) are test code, and the `plugins` of its configuration are
//! used.

use super::{Context, Contribution, Plugin, names};

pub struct ReactCosmos;

impl Plugin for ReactCosmos {
    fn name(&self) -> &'static str {
        "react-cosmos"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let config = contribution
            .read(context.root, "cosmos.config.json")
            .unwrap_or_default();
        if config.is_object() {
            contribution.packages.insert(self.name().into());
        }
        let dir = config["fixturesDir"].as_str().unwrap_or("__fixtures__");
        let suffix = config["fixtureFileSuffix"].as_str().unwrap_or("fixture");
        contribution.tests.extend([
            format!("**/{dir}/**"),
            format!("**/*.{suffix}.*"),
            format!("**/{suffix}.*"),
            "**/cosmos.decorator.*".to_string(),
        ]);
        for plugin in names(&config["plugins"]) {
            contribution.reference(plugin);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn fixtures_decorators_and_plugins_are_read() {
        let dir = project(&[(
            "cosmos.config.json",
            r#"{ "fixturesDir": "cosmos", "fixtureFileSuffix": "cosmos", "plugins": ["react-cosmos-plugin-vite", "./plugin.js"] }"#,
        )]);
        let found = setup(dir.path(), &declared(&["react-cosmos"]), &json!({}));
        assert_eq!(
            found.tests,
            strings(&[
                "**/cosmos/**",
                "**/*.cosmos.*",
                "**/cosmos.*",
                "**/cosmos.decorator.*"
            ])
        );
        assert_eq!(
            found.packages,
            declared(&["react-cosmos", "react-cosmos-plugin-vite"])
        );
        assert_eq!(
            found.files,
            strings(&["./cosmos.config.json", "./plugin.js"])
        );
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["react-cosmos"]), &json!({}));
        assert_eq!(
            found.tests,
            strings(&[
                "**/__fixtures__/**",
                "**/*.fixture.*",
                "**/fixture.*",
                "**/cosmos.decorator.*"
            ])
        );
        assert!(found.packages.is_empty());
    }
}
