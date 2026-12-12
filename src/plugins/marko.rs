//! Marko: the `import` statements at the top of each `.marko` file (also after `static`,
//! `server`, `client` or `$`) are a module of the graph; the rest is markup. Marko finds the
//! custom tags of a `components/` or `tags/` folder by their name, so their templates, scripts
//! and styles are production entries, and the files a `marko-tag.json` names (`template`,
//! `renderer`, `transform`...) too. A package with a `marko.json` is a tag library: it is used
//! when a template has one of the tags of its folder (`tags-dir`, `exports`), or always when it
//! names none. The compiled templates import `marko`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::compile::{Compiled, Compiler, keep};
use super::{Context, Contribution, Plugin};

pub struct Marko;

/// The files of a custom tag, under a `components/` or `tags/` folder at any depth.
const TAGS: &[&str] = &[
    "**/{components,tags}/**/*.marko",
    "**/{components,tags}/**/{component,component-browser}.{js,jsx,ts,tsx,mjs,cjs,mts,cts}",
    "**/{components,tags}/**/*.{component,component-browser}.{js,jsx,ts,tsx,mjs,cjs,mts,cts}",
    "**/{components,tags}/**/style.{css,less,scss,sass,styl,stylus}",
    "**/{components,tags}/**/*.style.{css,less,scss,sass,styl,stylus}",
];

/// The fields of a `marko-tag.json` that name a module.
const TAG_FIELDS: &[&str] = &[
    "template",
    "renderer",
    "parse",
    "migrate",
    "transform",
    "analyze",
    "translate",
];

impl Plugin for Marko {
    fn name(&self) -> &'static str {
        "marko"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        contribution
            .compilers
            .insert("marko".to_string(), Compiler(compile));
        // The compiled templates import its runtime.
        match context.manifest["devDependencies"]["marko"].is_null() {
            true => contribution
                .production_packages
                .insert(self.name().to_string()),
            false => contribution.packages.insert(self.name().to_string()),
        };
        contribution
            .production
            .extend(TAGS.iter().map(|glob| glob.to_string()));
        let mut tags = BTreeSet::new();
        let tag = regex::Regex::new(r"<([a-z][\w.-]*)").expect("the pattern compiles");
        for path in context.files {
            let Ok(source) = std::fs::read_to_string(path) else {
                continue;
            };
            let name = path.file_name().unwrap_or_default();
            if name == "marko-tag.json" {
                tag_definition(context, path, &source, contribution);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "marko")
            {
                tags.extend(tag.captures_iter(&source).map(|found| found[1].to_string()));
            }
        }
        for package in context.declared {
            let Some((dir, library)) = tag_library(context.root, package) else {
                continue;
            };
            let folder = library["tags-dir"].as_str().or(library["exports"].as_str());
            let used = match folder {
                Some(folder) => library_tags(&dir.join(folder))
                    .iter()
                    .any(|t| tags.contains(t)),
                None => true,
            };
            if used {
                contribution.production_packages.insert(package.clone());
            }
        }
    }
}

/// What a `marko-tag.json` names: files next to it, or packages.
fn tag_definition(context: &Context, path: &Path, source: &str, contribution: &mut Contribution) {
    let definition: Value = serde_json::from_str(source).unwrap_or_default();
    let folder = path.parent().unwrap_or(context.root);
    let folder = folder.strip_prefix(context.root).unwrap_or(folder);
    for field in TAG_FIELDS {
        for name in super::names(&definition[field]) {
            if !name.starts_with('.') {
                let package = sugomi_core::resolve::package_name(name).to_string();
                contribution.production_packages.insert(package);
            } else if let Some(file) =
                super::source_file(context.root, &folder.join(name).to_string_lossy())
            {
                contribution.production.push(globset::escape(&file));
            }
        }
    }
}

/// The folder and `marko.json` of an installed package, looked up from `root` up as Node.js does.
fn tag_library(root: &Path, package: &str) -> Option<(PathBuf, Value)> {
    root.ancestors().find_map(|dir| {
        let dir = dir.join("node_modules").join(package);
        let source = std::fs::read_to_string(dir.join("marko.json")).ok()?;
        Some((dir, serde_json::from_str(&source).unwrap_or_default()))
    })
}

/// The tags of a tag library's folder: each `.marko` file, and each folder with an `index.marko`
/// or a template of its name, also one level down.
fn library_tags(folder: &Path) -> BTreeSet<String> {
    let mut tags = BTreeSet::new();
    let entries = |dir: &Path| -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        entries.flatten().map(|entry| entry.path()).collect()
    };
    let tag = |path: &Path| -> Option<String> {
        let name = path.file_name()?.to_string_lossy().to_string();
        if path.is_dir() {
            let template = path.join(format!("{name}.marko"));
            return (path.join("index.marko").is_file() || template.is_file()).then_some(name);
        }
        name.strip_suffix(".marko").map(str::to_string)
    };
    for path in entries(folder) {
        match tag(&path) {
            Some(name) => {
                tags.insert(name);
            }
            None if path.is_dir() => tags.extend(entries(&path).iter().filter_map(|p| tag(p))),
            None => {}
        }
    }
    tags
}

/// A Marko template: its `import` statements, outside the markup.
fn compile(source: &str) -> Compiled {
    let import = regex::Regex::new(
        r#"(?m)^[ \t]*(?:(?:static|server|client|\$)[ \t]+)?(import\b[^;'"<>]*?['"]([^'"\n]+)['"][ \t]*;?)"#,
    )
    .expect("the pattern compiles");
    let ranges: Vec<_> = import
        .captures_iter(source)
        .filter(|found| !found[2].starts_with('<'))
        .filter_map(|found| found.get(1).map(|statement| statement.range()))
        .collect();
    Compiled {
        source: keep(source, &ranges),
        typescript: true,
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::{compile, library_tags};
    use serde_json::json;

    #[test]
    fn a_template_is_its_imports() {
        let compiled = compile(
            "import a from \"./a\";\nstatic import { b } from './b'\nimport c from \"<c>\";\n<p>import x from \"y\"</p>\n",
        );
        assert_eq!(
            compiled.source,
            format!(
                "import a from \"./a\";\n{}import {{ b }} from './b'\n{}\n{}\n",
                " ".repeat(7),
                " ".repeat(20),
                " ".repeat(24)
            )
        );
        assert!(compiled.typescript);
    }

    #[test]
    fn tag_files_are_entries_and_tag_definitions_name_modules() {
        let dir = project(&[
            (
                "src/tags/x/marko-tag.json",
                r#"{ "renderer": "./renderer", "transform": ["./gone.js", "transform-pkg/x"], "other": "./o.js" }"#,
            ),
            ("src/tags/x/renderer.js", ""),
            ("src/tags/y/marko-tag.json", "not json"),
        ]);
        std::fs::write(dir.path().join("src/binary.marko"), [0xff, 0xfe]).unwrap();
        let found = setup(dir.path(), &declared(&["marko"]), &json!({}));
        assert!(
            found
                .production
                .contains(&"src/tags/x/renderer.js".to_string())
        );
        assert!(
            found
                .production
                .contains(&"**/{components,tags}/**/*.marko".to_string())
        );
        assert_eq!(
            found.production_packages,
            declared(&["marko", "transform-pkg"])
        );
        assert!(found.compilers.contains_key("marko"));
    }

    #[test]
    fn a_tag_library_is_used_when_a_template_has_one_of_its_tags() {
        let dir = project(&[
            ("app/page.marko", "<lib-a/><nested-c/>"),
            (
                "node_modules/lib-a/marko.json",
                r#"{ "tags-dir": "./tags" }"#,
            ),
            ("node_modules/lib-a/tags/lib-a.marko", ""),
            (
                "node_modules/lib-b/marko.json",
                r#"{ "exports": "./tags" }"#,
            ),
            ("node_modules/lib-b/tags/lib-b/index.marko", ""),
            ("node_modules/lib-c/marko.json", r#"{ "tags-dir": "tags" }"#),
            ("node_modules/lib-c/tags/group/nested-c/nested-c.marko", ""),
            ("node_modules/lib-d/marko.json", "{}"),
            ("node_modules/lib-e/marko.json", "not json"),
            ("node_modules/plain/package.json", "{}"),
        ]);
        let root = dir.path().join("app");
        let packages = declared(&[
            "marko", "lib-a", "lib-b", "lib-c", "lib-d", "lib-e", "plain",
        ]);
        let manifest = json!({ "devDependencies": { "marko": "*" } });
        let found = setup(&root, &packages, &manifest);
        assert_eq!(
            found.production_packages,
            declared(&["lib-a", "lib-c", "lib-d", "lib-e"])
        );
        assert_eq!(found.packages, declared(&["marko"]));
    }

    #[test]
    fn the_tags_of_a_folder_are_its_templates_and_tag_folders() {
        let dir = project(&[
            ("a.marko", ""),
            ("b/index.marko", ""),
            ("c/c.marko", ""),
            ("group/d/index.marko", ""),
            ("group/e.marko", ""),
            ("group/f/other.js", ""),
            ("notes.txt", ""),
        ]);
        let tags: Vec<String> = library_tags(dir.path()).into_iter().collect();
        assert_eq!(tags, ["a", "b", "c", "d", "e"]);
        assert!(library_tags(&dir.path().join("missing")).is_empty());
    }
}
