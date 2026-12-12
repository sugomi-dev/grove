//! Capacitor: each native platform the project has (`android/`, `ios/`) is a package
//! (`@capacitor/android`), and the native projects load plugins without an `import`: those its
//! `capacitor.config.*` lists in `includePlugins` (for all platforms or for one), else every
//! installed package that declares itself a Capacitor plugin for the platform. All of them are
//! production packages.

use std::path::Path;

use serde_json::Value;

use super::{Context, Contribution, Plugin, names};

pub struct Capacitor;

/// Each platform and the files that show the project has it.
const PLATFORMS: &[(&str, &[&str])] = &[
    ("android", &["android/capacitor.settings.gradle"]),
    (
        "ios",
        &["ios/App/Podfile", "ios/App/CapApp-SPM/Package.swift"],
    ),
];

impl Plugin for Capacitor {
    fn name(&self) -> &'static str {
        "@capacitor/core"
    }

    fn enabled(&self, context: &Context) -> bool {
        context
            .declared
            .iter()
            .any(|package| package.starts_with("@capacitor/"))
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let Some(config) = contribution.config_file(context.root, &["capacitor.config"]) else {
            return;
        };
        let platforms: Vec<&str> = PLATFORMS
            .iter()
            .filter(|(_, files)| files.iter().any(|file| context.root.join(file).is_file()))
            .map(|(platform, _)| *platform)
            .collect();
        let mut plugins: Vec<String> = Vec::new();
        if platforms.is_empty() {
            plugins.extend(
                names(&config["includePlugins"])
                    .into_iter()
                    .map(String::from),
            );
        }
        let mut automatic = Vec::new();
        for platform in &platforms {
            let included = match &config[platform]["includePlugins"] {
                Value::Null => &config["includePlugins"],
                included => included,
            };
            match included {
                Value::Null => automatic.push(*platform),
                included => plugins.extend(names(included).into_iter().map(String::from)),
            }
            plugins.push(format!("@capacitor/{platform}"));
        }
        for package in context.declared.iter().filter(|_| !automatic.is_empty()) {
            let manifest = installed(context.root, package);
            if automatic
                .iter()
                .any(|platform| !manifest["capacitor"][platform].is_null())
            {
                plugins.push(package.clone());
            }
        }
        contribution.production_packages.extend(plugins);
    }
}

/// The `package.json` of an installed package, in the `node_modules` of the package or of a
/// folder above it; `null` when it is not installed.
fn installed(root: &Path, package: &str) -> Value {
    root.ancestors()
        .find_map(|dir| {
            let path = dir.join("node_modules").join(package).join("package.json");
            std::fs::read_to_string(path).ok()
        })
        .and_then(|source| serde_json::from_str(&source).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn included_plugins_and_platforms_are_production_packages() {
        let dir = project(&[(
            "capacitor.config.ts",
            r#"export default { appId: "x", includePlugins: ["@capacitor/camera"] };"#,
        )]);
        let found = setup(dir.path(), &declared(&["@capacitor/core"]), &json!({}));
        assert_eq!(found.production_packages, declared(&["@capacitor/camera"]));
        assert_eq!(found.files, strings(&["./capacitor.config.ts"]));
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["@capacitor/core"]), &json!({}));
        assert_eq!(found, Default::default());
    }

    #[test]
    fn a_platform_without_included_plugins_loads_the_installed_ones() {
        let dir = project(&[
            (
                "capacitor.config.json",
                r#"{ "includePlugins": ["@capacitor/camera"], "ios": { "includePlugins": ["@capacitor/share"] } }"#,
            ),
            ("android/capacitor.settings.gradle", ""),
            ("ios/App/CapApp-SPM/Package.swift", ""),
        ]);
        let found = setup(dir.path(), &declared(&["@capacitor/core"]), &json!({}));
        assert_eq!(
            found.production_packages,
            declared(&[
                "@capacitor/android",
                "@capacitor/camera",
                "@capacitor/ios",
                "@capacitor/share"
            ])
        );
        let dir = project(&[
            ("capacitor.config.json", "{}"),
            ("android/capacitor.settings.gradle", ""),
            (
                "node_modules/@capacitor/haptics/package.json",
                r#"{ "capacitor": { "android": { "src": "android" } } }"#,
            ),
            ("node_modules/lodash/package.json", "{}"),
            ("node_modules/broken/package.json", "{"),
        ]);
        let packages = declared(&["@capacitor/haptics", "lodash", "broken", "missing"]);
        let found = setup(dir.path(), &packages, &json!({}));
        assert_eq!(
            found.production_packages,
            declared(&["@capacitor/android", "@capacitor/haptics"])
        );
    }
}
