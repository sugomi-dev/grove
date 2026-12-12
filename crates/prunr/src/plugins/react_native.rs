//! React Native: its CLI (`@react-native-community/cli` and its platforms) runs without an
//! `import`, and `react-native.config.*` is tool code whose `dependencies` name the native
//! packages the CLI links into the app, and whose `platforms` name the packages of out-of-tree
//! platforms: both used in production.

use serde_json::Value;

use super::{Context, Contribution, Plugin};

pub struct ReactNative;

/// The CLI and its platforms.
const CLI: &[&str] = &[
    "@react-native-community/cli",
    "@react-native-community/cli-platform-android",
    "@react-native-community/cli-platform-ios",
];

const CONFIGS: &[&str] = &[
    "react-native.config.js",
    "react-native.config.cjs",
    "react-native.config.mjs",
    "react-native.config.ts",
];

impl Plugin for ReactNative {
    fn name(&self) -> &'static str {
        "react-native"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        contribution
            .packages
            .extend(CLI.iter().map(|name| name.to_string()));
        let config = CONFIGS
            .iter()
            .find_map(|name| contribution.read(context.root, name))
            .unwrap_or_default();
        if let Value::Object(dependencies) = &config["dependencies"] {
            let linked = dependencies.keys().cloned();
            contribution.production_packages.extend(linked);
        }
        if let Value::Object(platforms) = &config["platforms"] {
            let packages = platforms
                .values()
                .filter_map(|platform| platform["npmPackageName"].as_str());
            contribution
                .production_packages
                .extend(packages.map(str::to_string));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_cli_and_the_packages_its_config_names_are_used() {
        let dir = project(&[(
            "react-native.config.js",
            r#"module.exports = {
                dependencies: { "react-native-vector-icons": { platforms: { ios: null } } },
                platforms: { windows: { npmPackageName: "react-native-windows" }, other: {} },
            };"#,
        )]);
        let found = setup(dir.path(), &declared(&["react-native"]), &json!({}));
        assert_eq!(found.files, strings(&["./react-native.config.js"]));
        assert!(
            found
                .production_packages
                .contains("react-native-vector-icons")
        );
        assert!(found.packages.contains("@react-native-community/cli"));
        assert!(found.production_packages.contains("react-native-windows"));
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["react-native"]), &json!({}));
        assert_eq!(found.packages.len(), 3);
        assert!(found.files.is_empty());
    }
}
