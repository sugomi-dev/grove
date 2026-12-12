//! Electron: the `main` of `package.json` (or `index.js`) is the main process, a production entry
//! even in an app that is not published, looked up in the sources when it is a build
//! (`dist/main.js`). With electron-vite, its config is tool code and the inputs it gives the main,
//! preload and renderer processes (by default `src/main/index.*`, `src/preload/index.*` and the
//! scripts of `src/renderer/index.html`) are entries.
//!
//! electron-builder: its configuration (`electron-builder.*` or the `build` key of
//! `package.json`) names hook scripts it runs while packaging (`afterSign`, `afterPack`...): tool
//! code, or packages when they are not project files.
//!
//! Electron Forge: its configuration (`forge.config.*`, or `config.forge` of `package.json`,
//! which can name the file) is tool code; its makers, publishers and plugins given as
//! `{ name, config }` name packages, and its Vite and webpack plugins (also as
//! `new VitePlugin({ ... })`) name the entries of the processes, production code, and the
//! bundler configurations, tool code.

use serde_json::Value;

use std::path::Path;

use super::tools::{strings, yaml_values};
use super::{Context, Contribution, Plugin, normalize, source_file};

pub struct Electron;

impl Plugin for Electron {
    fn name(&self) -> &'static str {
        "electron"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let main = context.manifest["main"].as_str().unwrap_or("index.js");
        contribution
            .production
            .extend(source_file(context.root, main));
        if context.declared.contains("electron-vite") {
            electron_vite(context.root, contribution);
        }
    }
}

/// The processes electron-vite builds, with the entry each one has by default.
const PROCESSES: &[(&str, &str)] = &[
    ("main", "src/main/index.*"),
    ("preload", "src/preload/index.*"),
    ("renderer", "src/renderer/index.html"),
];

/// electron-vite: the inputs of each process in `electron.vite.config.*`, or its default entry;
/// for an HTML page, the module scripts it loads.
fn electron_vite(root: &Path, contribution: &mut Contribution) {
    let config = contribution
        .config_file(root, &["electron.vite.config"])
        .unwrap_or_default();
    for (process, default) in PROCESSES {
        let build = &config[*process]["build"];
        let rollup = match &build["rolldownOptions"] {
            Value::Null => &build["rollupOptions"],
            options => options,
        };
        let mut inputs = strings(&rollup["input"]);
        inputs.extend(strings(&build["lib"]["entry"]));
        if inputs.is_empty() {
            inputs.push(default);
        }
        for input in inputs {
            if !input.ends_with(".html") {
                let entry = source_file(root, input);
                let glob = || normalize(Path::new(input));
                contribution.production.push(entry.unwrap_or_else(glob));
                continue;
            }
            let page = normalize(Path::new(input));
            let html = std::fs::read_to_string(root.join(&page)).unwrap_or_default();
            let dir = Path::new(&page).parent().unwrap_or(Path::new(""));
            for src in super::vite::module_scripts(&html) {
                let path = normalize(&dir.join(src.trim_start_matches('/')));
                contribution.production.push(globset::escape(&path));
            }
        }
    }
}

pub struct ElectronBuilder;

/// Where electron-builder's configuration can be.
const CONFIGS: &[&str] = &[
    "electron-builder.yml",
    "electron-builder.yaml",
    "electron-builder.json",
    "electron-builder.json5",
    "electron-builder.js",
    "electron-builder.cjs",
    "electron-builder.mjs",
    "electron-builder.ts",
];

/// The options whose values are scripts it runs, as files or packages.
const HOOKS: &[&str] = &[
    "afterSign",
    "afterPack",
    "afterExtract",
    "afterAllArtifactBuild",
    "artifactBuildStarted",
    "artifactBuildCompleted",
    "beforePack",
    "beforeBuild",
    "onNodeModuleFile",
    "msiProjectCreated",
    "appxManifestCreated",
];

impl Plugin for ElectronBuilder {
    fn name(&self) -> &'static str {
        "electron-builder"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let hooks: Vec<String> = match &context.manifest["build"] {
            Value::Null => {
                let Some(name) = CONFIGS.iter().find(|n| context.root.join(n).is_file()) else {
                    return;
                };
                match name.ends_with(".yml") || name.ends_with(".yaml") {
                    true => {
                        let source = std::fs::read_to_string(context.root.join(name));
                        yaml_values(&source.unwrap_or_default(), HOOKS)
                    }
                    false => {
                        top_level_hooks(&contribution.read(context.root, name).unwrap_or_default())
                    }
                }
            }
            config => top_level_hooks(config),
        };
        contribution.packages.insert(self.name().into());
        for hook in hooks {
            match source_file(context.root, &hook) {
                Some(file) => contribution.files.push(format!("./{file}")),
                None => contribution.reference(&hook),
            }
        }
    }
}

/// The hooks of a configuration read as JSON.
fn top_level_hooks(config: &Value) -> Vec<String> {
    HOOKS
        .iter()
        .filter_map(|hook| config[*hook].as_str().map(String::from))
        .collect()
}

pub struct ElectronForge;

/// Where Electron Forge's configuration can be, when `config.forge` of `package.json` does not
/// hold it or name it.
const FORGE_CONFIGS: &[&str] = &[
    "forge.config.js",
    "forge.config.mjs",
    "forge.config.cjs",
    "forge.config.ts",
    "forge.config.mts",
    "forge.config.cts",
];

/// The bundler plugins of Electron Forge, by package and by the name a plain object gives them.
const BUNDLERS: &[(&str, &str)] = &[
    ("@electron-forge/plugin-vite", "vite"),
    ("@electron-forge/plugin-webpack", "webpack"),
];

impl Plugin for ElectronForge {
    fn name(&self) -> &'static str {
        "@electron-forge/cli"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let mut configs = Vec::new();
        let file = match &context.manifest["config"]["forge"] {
            Value::String(path) => Some(path.trim_start_matches("./").to_string()),
            Value::Null => FORGE_CONFIGS
                .iter()
                .find(|name| context.root.join(name).is_file())
                .map(|name| name.to_string()),
            config => {
                configs.push(config.clone());
                None
            }
        };
        if let Some(file) = file {
            configs.extend(contribution.read(context.root, &file));
            let source = std::fs::read_to_string(context.root.join(&file)).unwrap_or_default();
            for (module, kind) in BUNDLERS {
                let path = Path::new(&file);
                for options in super::static_config::imported_calls(&source, path, module) {
                    bundler(kind, &options, context.root, contribution);
                }
            }
        }
        if configs.is_empty() {
            return;
        }
        contribution.packages.insert(self.name().into());
        for config in &configs {
            let items = ["makers", "publishers", "plugins"]
                .iter()
                .flat_map(|key| listed(&config[*key]));
            for item in items {
                let Some(name) = item["name"].as_str() else {
                    continue;
                };
                contribution.reference(name);
                let kind = BUNDLERS
                    .iter()
                    .find(|(module, kind)| name == *module || name == *kind);
                if let Some((_, kind)) = kind {
                    bundler(kind, &item["config"], context.root, contribution);
                }
            }
        }
    }
}

/// A value, or each item of an array.
fn listed(value: &Value) -> Vec<&Value> {
    match value {
        Value::Array(items) => items.iter().collect(),
        Value::Null => Vec::new(),
        value => vec![value],
    }
}

/// The entries and bundler configurations the options of Forge's Vite or webpack plugin name.
fn bundler(kind: &str, options: &Value, root: &Path, contribution: &mut Contribution) {
    let mut entries = Vec::new();
    let mut configs = Vec::new();
    if kind == "vite" {
        for build in listed(&options["build"]) {
            entries.extend(strings(&build["entry"]));
            configs.extend(build["config"].as_str());
        }
        for renderer in listed(&options["renderer"]) {
            configs.extend(renderer["config"].as_str());
        }
    } else {
        configs.extend(options["mainConfig"].as_str());
        for renderer in listed(&options["renderer"]) {
            configs.extend(renderer["config"].as_str());
            for entry in listed(&renderer["entryPoints"]) {
                entries.extend(strings(&entry["js"]));
                entries.extend(strings(&entry["preload"]["js"]));
                configs.extend(entry["preload"]["config"].as_str());
            }
        }
    }
    for entry in entries {
        contribution.production.extend(source_file(root, entry));
    }
    for config in configs {
        contribution.read(root, config);
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_main_process_is_an_entry_also_from_a_build() {
        let dir = project(&[("src/main.ts", ""), ("index.js", "")]);
        let electron = declared(&["electron"]);
        let found = setup(dir.path(), &electron, &json!({ "main": "dist/main.js" }));
        assert_eq!(found.production, strings(&["src/main.ts"]));
        let found = setup(dir.path(), &electron, &json!({}));
        assert_eq!(found.production, strings(&["index.js"]));
        let found = setup(dir.path(), &electron, &json!({ "main": "gone.js" }));
        assert!(found.production.is_empty());
    }

    #[test]
    fn electron_vite_reads_its_config_and_its_processes_are_entries() {
        let dir = project(&[("electron.vite.config.ts", "export default {};")]);
        let found = setup(
            dir.path(),
            &declared(&["electron", "electron-vite"]),
            &json!({ "main": "./out/main/index.js" }),
        );
        assert_eq!(found.files, strings(&["./electron.vite.config.ts"]));
        assert_eq!(
            found.production,
            strings(&["src/main/index.*", "src/preload/index.*"])
        );
    }

    #[test]
    fn electron_vite_inputs_and_the_scripts_of_the_renderer_page_are_entries() {
        let dir = project(&[
            (
                "electron.vite.config.mjs",
                r#"export default {
                    main: { build: { rollupOptions: { input: { index: "src/main/app.ts", gone: "src/gone" } } } },
                    preload: { build: { rolldownOptions: { input: "src/preload/a.ts" }, lib: { entry: ["src/preload/b.ts"] } } },
                    renderer: { build: { rollupOptions: { input: "web/page.html" } } },
                };"#,
            ),
            ("src/main/app.ts", ""),
            ("src/preload/a.ts", ""),
            ("src/preload/b.ts", ""),
            (
                "web/page.html",
                r#"<script type="module" src="./main.ts"></script><script type="module" src="/x.ts"></script>"#,
            ),
        ]);
        let found = setup(
            dir.path(),
            &declared(&["electron", "electron-vite"]),
            &json!({ "main": "out/main/index.js" }),
        );
        assert_eq!(
            found.production,
            strings(&[
                "src/main/app.ts",
                "src/gone",
                "src/preload/a.ts",
                "src/preload/b.ts",
                "web/main.ts",
                "web/x.ts",
            ])
        );
    }

    #[test]
    fn electron_forge_makers_and_the_entries_and_configs_of_its_bundlers() {
        let dir = project(&[
            (
                "forge.config.ts",
                r#"import { VitePlugin } from "@electron-forge/plugin-vite";
                   export default {
                       makers: [{ name: "@electron-forge/maker-zip", config: {} }, new MakerDeb({})],
                       publishers: { name: "@electron-forge/publisher-github" },
                       plugins: [new VitePlugin({
                           build: [{ entry: "src/main.ts", config: "vite.main.config.ts" }, "bad"],
                           renderer: [{ name: "main_window", config: "vite.renderer.config.ts" }],
                       })],
                   };"#,
            ),
            ("vite.main.config.ts", "export default {};"),
            ("vite.renderer.config.ts", "export default {};"),
            ("src/main.ts", ""),
        ]);
        let forge = declared(&["@electron-forge/cli"]);
        let found = setup(dir.path(), &forge, &json!({}));
        assert_eq!(found.production, strings(&["src/main.ts"]));
        assert_eq!(
            found.files,
            strings(&[
                "./forge.config.ts",
                "./vite.main.config.ts",
                "./vite.renderer.config.ts"
            ])
        );
        assert_eq!(
            found.packages,
            declared(&[
                "@electron-forge/cli",
                "@electron-forge/maker-zip",
                "@electron-forge/publisher-github"
            ])
        );
        let dir = project(&[
            ("webpack.main.config.js", "module.exports = {};"),
            ("webpack.renderer.config.js", "module.exports = {};"),
            ("webpack.preload.config.js", "module.exports = {};"),
            ("src/renderer.ts", ""),
            ("src/preload.ts", ""),
        ]);
        let manifest = json!({ "config": { "forge": { "plugins": [{
            "name": "@electron-forge/plugin-webpack",
            "config": {
                "mainConfig": "./webpack.main.config.js",
                "renderer": { "config": "./webpack.renderer.config.js", "entryPoints": [{
                    "js": "./src/renderer.ts",
                    "preload": { "js": "./src/preload.ts", "config": "./webpack.preload.config.js" }
                }] }
            }
        }, { "config": {} }] } } });
        let found = setup(dir.path(), &forge, &manifest);
        assert_eq!(
            found.production,
            strings(&["src/renderer.ts", "src/preload.ts"])
        );
        assert_eq!(found.files.len(), 3);
        assert!(found.packages.contains("@electron-forge/plugin-webpack"));
        let dir = project(&[("config/forge.js", "module.exports = { makers: [] };")]);
        let manifest = json!({ "config": { "forge": "./config/forge.js" } });
        let found = setup(dir.path(), &forge, &manifest);
        assert_eq!(found.files, strings(&["./config/forge.js"]));
        let found = setup(dir.path(), &forge, &json!({}));
        assert_eq!(found, Default::default());
    }

    #[test]
    fn electron_builder_hooks_are_tool_files_or_packages() {
        let dir = project(&[
            (
                "electron-builder.yml",
                "appId: x\nafterSign: scripts/notarize.js\nafterPack: electron-builder-after-pack\n",
            ),
            ("scripts/notarize.js", ""),
        ]);
        let found = setup(dir.path(), &declared(&["electron-builder"]), &json!({}));
        assert_eq!(found.files, strings(&["./scripts/notarize.js"]));
        assert_eq!(
            found.packages,
            declared(&["electron-builder", "electron-builder-after-pack"])
        );
        let dir = project(&[("scripts/pack.js", "")]);
        let manifest = json!({ "build": { "afterPack": "./scripts/pack.js", "appId": "x" } });
        let found = setup(dir.path(), &declared(&["electron-builder"]), &manifest);
        assert_eq!(found.files, strings(&["./scripts/pack.js"]));
        let found = setup(dir.path(), &declared(&["electron-builder"]), &json!({}));
        assert_eq!(found, Default::default());
        let dir = project(&[(
            "electron-builder.json",
            r#"{ "afterSign": "notarize-hook" }"#,
        )]);
        let found = setup(dir.path(), &declared(&["electron-builder"]), &json!({}));
        assert!(found.packages.contains("notarize-hook"));
    }
}
