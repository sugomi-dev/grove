//! Stencil (`@stencil/core`): the compiler finds the components itself, so every `.tsx` file of
//! the source folder (`srcDir` of `stencil.config.*`, `src/` by default) is a production entry
//! and a class `@Component` decorates is used; the `globalScript` too. The specs and e2e tests
//! are test code, and so are the `setupFiles` of the `testing` options. The packages the
//! stylesheets of the components (`styleUrl`, `styleUrls`) and the `globalStyle` use are used in
//! production. With the config, the package is used.

use std::path::Path;

use serde_json::Value;

use super::{Context, Contribution, Plugin, names};

pub struct Stencil;

impl Plugin for Stencil {
    fn name(&self) -> &'static str {
        "@stencil/core"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        contribution
            .registering
            .push((self.name().to_string(), "Component".to_string()));
        contribution.tests.extend([
            "**/*.spec.{ts,tsx}".to_string(),
            "**/*.e2e.{ts,tsx}".to_string(),
        ]);
        let config = ["stencil.config.ts", "stencil.config.js"]
            .iter()
            .find_map(|name| {
                let source = std::fs::read_to_string(context.root.join(name)).ok()?;
                contribution.files.push(format!("./{name}"));
                contribution
                    .production_packages
                    .insert(self.name().to_string());
                super::static_config::constant(&source, Path::new(name), "config")
            })
            .unwrap_or_default();
        let source = super::normalize(Path::new(config["srcDir"].as_str().unwrap_or("src")));
        contribution.production.push(format!("{source}/**/*.tsx"));
        if let Some(script) = config["globalScript"].as_str() {
            let script = super::normalize(Path::new(script));
            contribution.production.push(globset::escape(&script));
        }
        let mut styles: Vec<String> = config["globalStyle"]
            .as_str()
            .into_iter()
            .map(String::from)
            .collect();
        // Stencil 5: `outputTargets: [{ type: "global-style", input: "src/global.css" }]`.
        if let Value::Array(targets) = &config["outputTargets"] {
            let inputs = targets
                .iter()
                .filter(|target| target["type"] == "global-style")
                .filter_map(|target| target["input"].as_str());
            styles.extend(inputs.map(String::from));
        }
        let testing = &config["testing"];
        for setup in names(&testing["setupFiles"])
            .into_iter()
            .chain(names(&testing["setupFilesAfterEnv"]))
        {
            contribution.reference(setup);
        }
        styles.extend(component_styles(context, &source));
        for style in styles {
            let packages = crate::stylesheets::packages(&context.root.join(style));
            contribution.production_packages.extend(packages);
        }
    }
}

/// The stylesheets the components of the source folder name in `styleUrl` and `styleUrls`,
/// relative to the root.
fn component_styles(context: &Context, source: &str) -> Vec<String> {
    let urls = regex::Regex::new(r#"styleUrls?\s*:\s*(\[[^\]]*\]|['"][^'"]*['"])"#)
        .expect("the pattern compiles");
    let quoted = regex::Regex::new(r#"['"]([^'"]+)['"]"#).expect("the pattern compiles");
    let mut found = Vec::new();
    for path in context.files {
        let Ok(relative) = path.strip_prefix(context.root.join(source)) else {
            continue;
        };
        let is_component = relative
            .extension()
            .is_some_and(|extension| extension == "tsx");
        let Some(source) = is_component
            .then(|| std::fs::read_to_string(path).ok())
            .flatten()
        else {
            continue;
        };
        let folder = path.parent().unwrap_or(context.root);
        for value in urls.captures_iter(&source) {
            for url in quoted.captures_iter(&value[1]) {
                let style = folder.join(&url[1]);
                let style = style.strip_prefix(context.root).unwrap_or(&style);
                found.push(super::normalize(style));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_components_of_the_source_folder_and_the_global_script_are_entries() {
        let dir = project(&[
            (
                "stencil.config.ts",
                r#"import { Config } from "@stencil/core";
                   export const config: Config = {
                     srcDir: "./lib/",
                     globalScript: "lib/global/app.ts",
                     globalStyle: "lib/global/app.css",
                     outputTargets: [{ type: "www" }, { type: "global-style", input: "lib/theme.scss" }, { type: "global-style" }],
                     testing: { setupFiles: ["./setup.ts"], setupFilesAfterEnv: "jest-extended" },
                   };"#,
            ),
            ("lib/global/app.css", "@import \"normalize.css\";"),
            ("lib/theme.scss", "@use \"open-props/style\";"),
            (
                "lib/components/a/a.tsx",
                r#"@Component({ tag: "x-a", styleUrl: "a.css" }) class A {}
                   @Component({ tag: "x-b", styleUrls: ["../b.scss", 'c.css'] }) class B {}"#,
            ),
            ("lib/components/a/a.css", "@import \"pkg-a/a.css\";"),
            ("lib/components/b.scss", "@use \"pkg-b\";"),
            (
                "lib/components/a/notes.ts",
                "const x = { styleUrl: \"no.css\" };",
            ),
            ("other/c.tsx", "styleUrl: \"no.css\""),
        ]);
        std::fs::write(dir.path().join("lib/components/a/binary.tsx"), [0xff, 0xfe]).unwrap();
        let found = setup(dir.path(), &declared(&["@stencil/core"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&["lib/**/*.tsx", "lib/global/app.ts"])
        );
        assert_eq!(
            found.tests,
            strings(&["**/*.spec.{ts,tsx}", "**/*.e2e.{ts,tsx}"])
        );
        assert_eq!(
            found.production_packages,
            declared(&[
                "@stencil/core",
                "normalize.css",
                "open-props",
                "pkg-a",
                "pkg-b"
            ])
        );
        assert_eq!(found.files, strings(&["./stencil.config.ts", "./setup.ts"]));
        assert_eq!(found.packages, declared(&["jest-extended"]));
        let pair = ("@stencil/core".to_string(), "Component".to_string());
        assert_eq!(found.registering, [pair]);
    }

    #[test]
    fn without_a_config_the_source_folder_is_src() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["@stencil/core"]), &json!({}));
        assert_eq!(found.production, strings(&["src/**/*.tsx"]));
        assert!(found.production_packages.is_empty());
    }
}
