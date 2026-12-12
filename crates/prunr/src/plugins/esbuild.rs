//! esbuild: the files the scripts bundle (`esbuild src/app.ts --bundle`), and a build script
//! (`esbuild.config.mjs`) with the `entryPoints` it passes to `build` or `context`.

use std::path::Path;

use super::{Context, Contribution, Plugin, static_config, tools};

pub struct Esbuild;

/// The names of its build scripts, without their extension.
const STEMS: &[&str] = &["esbuild.config", "esbuild"];
const EXTENSIONS: &[&str] = &["js", "mjs", "cjs", "ts", "mts", "cts"];

impl Plugin for Esbuild {
    fn name(&self) -> &'static str {
        "esbuild"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        for arguments in context.arguments("esbuild") {
            contribution.entry_arguments(context.root, &arguments);
        }
        for stem in STEMS {
            for extension in EXTENSIONS {
                let name = format!("{stem}.{extension}");
                if contribution.read(context.root, &name).is_none() {
                    continue;
                }
                let source = std::fs::read_to_string(context.root.join(&name)).unwrap_or_default();
                let entries =
                    static_config::property_values(&source, Path::new(&name), "entryPoints");
                contribution
                    .production
                    .extend(entries.iter().flat_map(|path| tools::entry(path)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_scripts_arguments_and_the_entry_points_of_a_build_script_are_entries() {
        let dir = project(&[
            (
                "esbuild.mjs",
                r#"await context({ entryPoints: ["./src/a.ts", "src/b"], outdir: "dist" });"#,
            ),
            ("src/cli.ts", ""),
            ("src/[id].ts", ""),
        ]);
        let manifest = json!({
            "scripts": {
                "build": "esbuild ./src/cli.ts src/[id].ts 'src/workers/*.ts' --bundle --outdir=dist gone.ts"
            }
        });
        let found = setup(dir.path(), &declared(&["esbuild"]), &manifest);
        assert_eq!(
            found.production,
            strings(&[
                "src/cli.ts",
                "src/[[]id[]].ts",
                "src/workers/*.ts",
                "src/a.ts",
                "src/b",
                "src/b.*"
            ])
        );
        assert_eq!(found.files, strings(&["./esbuild.mjs"]));
    }
}
