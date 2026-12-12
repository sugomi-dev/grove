//! Metro (React Native's bundler, also under Expo): `metro.config.*` is tool code, and the
//! transformer, minifier and asset plugins it names are packages or files it loads. A
//! platform-specific file (`button.ios.tsx`) is picked by Metro for `./button`, which Node.js
//! would not resolve, so those in `src/` (of the `projectRoot`, whose `index.*` is the entry) are
//! production entries.

use std::path::Path;

use serde_json::Value;

use super::{Context, Contribution, Plugin, normalize};

pub struct Metro;

/// The platforms Metro resolves a file for, and the extensions of the sources it reads.
const PLATFORMS: &[&str] = &["ios", "android", "windows", "web", "native", "default"];
const EXTENSIONS: &[&str] = &["js", "jsx", "json", "ts", "tsx"];

impl Plugin for Metro {
    fn name(&self) -> &'static str {
        "metro"
    }

    fn enabled(&self, context: &Context) -> bool {
        ["metro", "@react-native/metro-config", "expo"]
            .iter()
            .any(|name| context.declared.contains(*name))
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let config = contribution
            .config_file(context.root, &["metro.config", ".config/metro"])
            .unwrap_or_default();
        let listed = |value: &Value| -> Vec<String> {
            let items = value.as_array().into_iter().flatten();
            items.filter_map(Value::as_str).map(String::from).collect()
        };
        let mut platforms: Vec<String> = PLATFORMS.iter().map(|p| p.to_string()).collect();
        platforms.extend(listed(&config["resolver"]["platforms"]));
        let mut extensions = listed(&config["resolver"]["sourceExts"]);
        if extensions.is_empty() {
            extensions = EXTENSIONS.iter().map(|e| e.to_string()).collect();
        }
        let files = format!(
            "src/**/*.{{{}}}.{{{}}}",
            platforms.join(","),
            extensions.join(",")
        );
        match config["projectRoot"].as_str() {
            Some(root) => {
                let root = normalize(Path::new(root));
                let base = |glob: &str| match root.as_str() {
                    "" => glob.to_string(),
                    root => format!("{root}/{glob}"),
                };
                contribution.production.push(base("index.*"));
                contribution.production.push(base(&files));
            }
            None => contribution.production.push(files),
        }
        let transformer = &config["transformer"];
        let loaded = [
            &config["transformerPath"],
            &transformer["minifierPath"],
            &transformer["babelTransformerPath"],
        ];
        let mut names: Vec<String> = loaded
            .iter()
            .filter_map(|value| value.as_str())
            .map(String::from)
            .collect();
        names.extend(listed(&transformer["assetPlugins"]));
        for name in names {
            contribution.reference(&name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn platform_files_are_entries_and_the_transformers_are_used() {
        let dir = project(&[(
            "metro.config.js",
            r#"module.exports = {
                transformerPath: "./tools/transform.js",
                transformer: {
                    babelTransformerPath: require.resolve("react-native-svg-transformer"),
                    assetPlugins: ["expo-asset/tools/hashAssetFiles"],
                },
                resolver: { platforms: ["macos"], sourceExts: ["ts", "tsx"] },
            };"#,
        )]);
        let found = setup(dir.path(), &declared(&["metro"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&["src/**/*.{ios,android,windows,web,native,default,macos}.{ts,tsx}"])
        );
        assert_eq!(
            found.files,
            strings(&["./metro.config.js", "./tools/transform.js"])
        );
        assert_eq!(
            found.packages,
            declared(&["expo-asset", "react-native-svg-transformer"])
        );
    }

    #[test]
    fn a_project_root_has_its_index_and_its_platform_files() {
        let dir = project(&[(
            ".config/metro.json",
            r#"{ "projectRoot": "./apps/mobile/" }"#,
        )]);
        let found = setup(
            dir.path(),
            &declared(&["@react-native/metro-config"]),
            &json!({}),
        );
        let files = "src/**/*.{ios,android,windows,web,native,default}.{js,jsx,json,ts,tsx}";
        assert_eq!(
            found.production,
            strings(&["apps/mobile/index.*", &format!("apps/mobile/{files}")])
        );
        let dir = project(&[(
            "metro.config.js",
            r#"module.exports = { projectRoot: "." };"#,
        )]);
        let found = setup(dir.path(), &declared(&["metro"]), &json!({}));
        assert_eq!(found.production, strings(&["index.*", files]));
    }
}
