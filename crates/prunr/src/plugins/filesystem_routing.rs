//! filesystem-routing (SolidJS): the routes are production entries, in `src/routes/` of the Vite
//! root, or in the `dir` (with the `extensions`) its Vite plugin gets in `vite.config.*`.

use std::path::Path;

use serde_json::Value;

use super::{CONFIG_EXTENSIONS, Context, Contribution, Plugin, normalize};

pub struct FilesystemRouting;

const DIR: &str = "src/routes";
const EXTENSIONS: &[&str] = &["js", "jsx", "ts", "tsx", "tsrx"];

impl Plugin for FilesystemRouting {
    fn name(&self) -> &'static str {
        "filesystem-routing"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let (root, calls) = CONFIG_EXTENSIONS
            .iter()
            .find_map(|extension| {
                let name = format!("vite.config.{extension}");
                let source = std::fs::read_to_string(context.root.join(&name)).ok()?;
                let path = Path::new(&name);
                let config = super::static_config(&source, path).unwrap_or_default();
                let root = config["root"].as_str().unwrap_or_default().to_string();
                let calls =
                    super::static_config::imported_calls(&source, path, "filesystem-routing/vite");
                Some((root, calls))
            })
            .unwrap_or_default();
        let calls = match calls.is_empty() {
            true => vec![Value::Null],
            false => calls,
        };
        for options in calls {
            let dir = options["dir"].as_str().unwrap_or(DIR);
            let named: Vec<&str> = options["extensions"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let extensions = match named.is_empty() {
                true => EXTENSIONS.join(","),
                false => named.join(","),
            };
            let dir = normalize(&Path::new(&root).join(dir));
            contribution
                .production
                .push(format!("{dir}/**/*.{{{extensions}}}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_routes_are_in_the_folder_the_vite_plugin_gets() {
        let routing = declared(&["filesystem-routing"]);
        let dir = project(&[]);
        let found = setup(dir.path(), &routing, &json!({}));
        assert_eq!(
            found.production,
            strings(&["src/routes/**/*.{js,jsx,ts,tsx,tsrx}"])
        );
        let dir = project(&[(
            "vite.config.mjs",
            r#"import routing from "filesystem-routing/vite";
               export default { root: "./app", plugins: [routing({ dir: "views", extensions: ["tsx", 1] }), routing()] };"#,
        )]);
        let found = setup(dir.path(), &routing, &json!({}));
        assert_eq!(
            found.production,
            strings(&[
                "app/views/**/*.{tsx}",
                "app/src/routes/**/*.{js,jsx,ts,tsx,tsrx}"
            ])
        );
    }
}
