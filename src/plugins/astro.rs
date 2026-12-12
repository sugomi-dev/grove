//! Astro: the frontmatter (between the `---` lines at the top) and the `<script>` elements of
//! each `.astro` file are a module of the graph, in TypeScript. The pages, the content
//! collections (and their config), the middleware and the actions are production entries, and
//! so is `astro.config.*`, as `astro add` keeps integrations in `dependencies`; and the compiled
//! components import `astro`'s runtime. `astro:content`, `astro:assets`... are URLs of a
//! scheme, which prunr leaves alone.
//!
//! Its integrations: with Astro DB, `db/config.*` and `db/seed.*` are entries; with Markdoc,
//! `markdoc.config.*` is tool code and the components it renders nodes and tags with are
//! production entries; with Starlight, the `components` it overrides (in `astro.config.*`) are
//! production entries and a `customCss` package counts as used; astro-og-canvas loads
//! `canvaskit-wasm`.

use std::path::Path;

use serde_json::Value;

use super::compile::{Compiled, Compiler, keep, script_blocks};
use super::{CONFIG_EXTENSIONS, Context, Contribution, Plugin, names, source_file, static_config};

pub struct Astro;

/// The files Astro loads by convention.
const ENTRIES: &[&str] = &[
    "src/pages/**",
    "src/content/**",
    "src/content.config.*",
    "src/content/config.*",
    "src/middleware.*",
    "src/middleware/index.*",
    "src/actions/index.*",
    "astro.config.*",
];

impl Plugin for Astro {
    fn name(&self) -> &'static str {
        "astro"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        contribution
            .compilers
            .insert("astro".to_string(), Compiler(compile));
        contribution
            .production
            .extend(ENTRIES.iter().map(|glob| glob.to_string()));
        contribution.production_packages.insert("astro".to_string());
        let declared = |name: &str| context.declared.contains(name);
        if declared("@astrojs/db") {
            contribution
                .tests
                .extend(["db/config.*", "db/seed.*"].map(String::from));
        }
        if declared("astro-og-canvas") {
            // It loads its renderer, an optional peer, by name.
            let canvaskit = "canvaskit-wasm".to_string();
            contribution.production_packages.insert(canvaskit);
        }
        if declared("@astrojs/markdoc") {
            markdoc(context.root, contribution);
        }
        if declared("@astrojs/starlight") {
            starlight(context.root, contribution);
        }
    }
}

/// The components `markdoc.config.*` renders its nodes and tags with: production entries.
fn markdoc(root: &Path, contribution: &mut Contribution) {
    let config = ["mjs", "js", "ts", "mts"]
        .iter()
        .find_map(|extension| contribution.read(root, &format!("markdoc.config.{extension}")))
        .unwrap_or_default();
    let renderables = ["nodes", "tags"]
        .iter()
        .filter_map(|key| config[*key].as_object())
        .flat_map(|items| items.values());
    for item in renderables {
        let render = &item["render"];
        let specifier = match render {
            Value::String(specifier) => Some(specifier.as_str()),
            render => ["Component", "file", "path"]
                .iter()
                .find_map(|key| render[*key].as_str()),
        };
        let Some(specifier) = specifier else {
            continue;
        };
        let path = specifier.split('#').next().unwrap_or_default();
        contribution.production.extend(source_file(root, path));
    }
}

/// The options Starlight gets in `astro.config.*`: its `components` overrides are production
/// entries, and a `customCss` that is not a file is a package (`@fontsource/inter`).
fn starlight(root: &Path, contribution: &mut Contribution) {
    let config = CONFIG_EXTENSIONS
        .iter()
        .find_map(|extension| {
            let name = format!("astro.config.{extension}");
            let source = std::fs::read_to_string(root.join(&name)).ok()?;
            static_config(&source, Path::new(&name))
        })
        .unwrap_or_default();
    let integrations = config["integrations"].as_array().into_iter().flatten();
    for options in integrations {
        if let Value::Object(components) = &options["components"] {
            for path in components.values().filter_map(Value::as_str) {
                contribution.production.extend(source_file(root, path));
            }
        }
        for css in names(&options["customCss"]) {
            if !css.starts_with(['.', '/']) {
                let package = sugomi_core::resolve::package_name(css).to_string();
                contribution.production_packages.insert(package);
            }
        }
    }
}

fn compile(source: &str) -> Compiled {
    let frontmatter =
        regex::Regex::new(r"(?ms)\A\s*---\r?\n(.*?)^---").expect("the pattern compiles");
    let (mut scripts, _) = script_blocks(source);
    scripts.extend(
        frontmatter
            .captures(source)
            .and_then(|captures| captures.get(1))
            .map(|content| content.range()),
    );
    Compiled {
        source: keep(source, &scripts),
        typescript: true,
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn an_astro_file_is_its_frontmatter_and_scripts_and_pages_are_entries() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["astro"]), &json!({}));
        let compile = found.compilers["astro"].0;
        let compiled = compile("---\na\n---\n<p>---</p><script>b</script>");
        assert_eq!(
            compiled.source,
            format!("   \na\n   \n{}b{}", " ".repeat(18), " ".repeat(9))
        );
        assert!(compiled.typescript);
        assert_eq!(compile("<p>a</p>").source, "        ");
        assert!(found.production.contains(&"src/content/**".to_string()));
        assert!(found.production.contains(&"astro.config.*".to_string()));
        assert_eq!(found.production_packages, declared(&["astro"]));
        assert!(found.tests.is_empty() && found.files.is_empty());
    }

    #[test]
    fn the_integrations_add_their_entries_and_packages() {
        let dir = project(&[
            (
                "astro.config.mjs",
                r#"import starlight from "@astrojs/starlight";
                   export default { integrations: [db(), starlight({
                       components: { Head: "./src/Head.astro", Gone: "./src/Gone.astro", Bad: 1 },
                       customCss: ["@fontsource/inter/400.css", "./src/custom.css"],
                   })] };"#,
            ),
            ("src/Head.astro", ""),
            (
                "markdoc.config.mjs",
                r#"export default { nodes: { heading: { render: component("./src/H.astro") } },
                   tags: { a: { render: "./src/A.astro#A" }, b: { render: { file: "./src/B.astro" } },
                           c: { render: { other: "x" } }, d: {} } };"#,
            ),
            ("src/H.astro", ""),
            ("src/A.astro", ""),
            ("src/B.astro", ""),
        ]);
        let all = declared(&[
            "astro",
            "@astrojs/db",
            "@astrojs/markdoc",
            "@astrojs/starlight",
            "astro-og-canvas",
        ]);
        let found = setup(dir.path(), &all, &json!({}));
        assert_eq!(found.tests, strings(&["db/config.*", "db/seed.*"]));
        assert_eq!(found.files, strings(&["./markdoc.config.mjs"]));
        let entries = &found.production[super::ENTRIES.len()..];
        assert_eq!(
            entries,
            strings(&[
                "src/H.astro",
                "src/A.astro",
                "src/B.astro",
                "src/Head.astro"
            ])
        );
        assert_eq!(
            found.production_packages,
            declared(&["@fontsource/inter", "astro", "canvaskit-wasm"])
        );
        let dir = project(&[]);
        let found = setup(dir.path(), &all, &json!({}));
        assert_eq!(found.production.len(), super::ENTRIES.len());
    }
}
