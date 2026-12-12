//! The unplugins of the Vue ecosystem, which give the app files no `import` names:
//!
//! - `unplugin-vue-components` and `unplugin-auto-import` write what they import into a
//!   declaration file (`components.d.ts`, `auto-imports.d.ts`, at the root or in `src/`). A
//!   component it lists is used when a template has its tag (`<TheHeader>`, `<the-header>`), and
//!   a function (`useCounter`) when another file has its name: then its file is an entry, or its
//!   package is used in production.
//! - `unplugin-vue-router` turns `src/pages/` into routes, also as `vue-router/vite` (a
//!   `vue-router` whose declaration file it generated).
//! - `unplugin-vue-markdown` makes `.md` files Vue components: their `<script>` elements are a
//!   module.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::compile::Compiler;
use super::{Context, Contribution, Plugin};

/// The extensions of the files whose code can use an auto-imported name.
const CODE: &[&str] = &[
    "vue", "md", "ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs",
];

/// The declaration files at the root or in `src/` that start with `signature`, relative to the
/// root, with their source.
fn generated(context: &Context, signature: &str) -> Vec<(String, String)> {
    relative_files(context)
        .filter(|path| path.ends_with(".d.ts") && (!path.contains('/') || path.starts_with("src/")))
        .filter_map(|path| {
            let source = std::fs::read_to_string(context.root.join(&path)).ok()?;
            let head: String = source.chars().take(300).collect();
            head.contains(signature).then_some((path, source))
        })
        .collect()
}

/// The files of the project, relative to the root.
fn relative_files<'c>(context: &'c Context) -> impl Iterator<Item = String> + 'c {
    context.files.iter().filter_map(|path| {
        let path = path.strip_prefix(context.root).ok()?;
        Some(
            path.to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/"),
        )
    })
}

/// What a declaration file names: each name with the module it comes from
/// (`TheHeader: typeof import('./src/components/TheHeader.vue')['default']`,
/// `export { useCounter } from './src/composables/counter'`).
fn declared_names(source: &str) -> Vec<(String, String)> {
    let typed = regex::Regex::new(r#"([\w$]+)\s*:\s*typeof\s+import\(\s*['"]([^'"]+)['"]\s*\)"#)
        .expect("the pattern compiles");
    let exported =
        regex::Regex::new(r#"export\s+(?:type\s+)?\{([^}]*)\}\s*from\s*['"]([^'"]+)['"]"#)
            .expect("the pattern compiles");
    let mut found: Vec<(String, String)> = typed
        .captures_iter(source)
        .map(|captures| (captures[1].to_string(), captures[2].to_string()))
        .collect();
    for captures in exported.captures_iter(source) {
        for name in captures[1].split(',') {
            let name = name.rsplit(" as ").next().unwrap_or_default().trim();
            if !name.is_empty() {
                found.push((name.to_string(), captures[2].to_string()));
            }
        }
    }
    found
}

/// `TheHeader` as a tag in kebab case: `the-header`.
fn kebab(name: &str) -> String {
    let mut kebab = String::new();
    for (index, character) in name.chars().enumerate() {
        if character.is_ascii_uppercase() {
            if index > 0 {
                kebab.push('-');
            }
            kebab.push(character.to_ascii_lowercase());
        } else {
            kebab.push(character);
        }
    }
    kebab
}

/// What a module a declaration file names is: a package, or a project file (relative to the
/// declaration file's folder), if it exists.
enum Target {
    Package(String),
    File(Option<String>),
}

impl Target {
    fn of(context: &Context, declaration: &str, module: &str) -> Target {
        if !module.starts_with('.') {
            return Target::Package(sugomi_core::resolve::package_name(module).to_string());
        }
        let folder = Path::new(declaration).parent().unwrap_or(Path::new(""));
        let path = folder.join(module).to_string_lossy().to_string();
        Target::File(super::source_file(context.root, &path))
    }

    fn file(&self) -> Option<&str> {
        match self {
            Target::File(file) => file.as_deref(),
            Target::Package(_) => None,
        }
    }

    fn mark_used(self, contribution: &mut Contribution) {
        match self {
            Target::Package(package) => {
                contribution.production_packages.insert(package);
            }
            Target::File(file) => contribution
                .production
                .extend(file.map(|file| globset::escape(&file))),
        }
    }
}

/// The tags of the templates (`.vue` and `.md` files) and the names in the code of each file.
struct Usage {
    tags: BTreeSet<String>,
    names: BTreeMap<String, BTreeSet<String>>,
}

impl Usage {
    fn of(context: &Context) -> Usage {
        let tag = regex::Regex::new(r"<([A-Za-z][\w.-]*)").expect("the pattern compiles");
        let word = regex::Regex::new(r"[A-Za-z_$][\w$]*").expect("the pattern compiles");
        let mut usage = Usage {
            tags: BTreeSet::new(),
            names: BTreeMap::new(),
        };
        for path in relative_files(context) {
            let extension = path.rsplit('.').next().unwrap_or_default();
            if !CODE.contains(&extension) || path.ends_with(".d.ts") {
                continue;
            }
            let Ok(source) = std::fs::read_to_string(context.root.join(&path)) else {
                continue;
            };
            if ["vue", "md"].contains(&extension) {
                usage.tags.extend(
                    tag.captures_iter(&source)
                        .map(|captures| captures[1].to_string()),
                );
            }
            for name in word.find_iter(&source) {
                let files = usage.names.entry(name.as_str().to_string()).or_default();
                files.insert(path.clone());
            }
        }
        usage
    }

    /// Whether a template has the component's tag.
    fn tag(&self, name: &str) -> bool {
        let kebab = kebab(name);
        [
            name.to_string(),
            format!("Lazy{name}"),
            format!("lazy-{kebab}"),
            kebab,
        ]
        .iter()
        .any(|tag| self.tags.contains(tag))
    }

    /// Whether a file other than `own` has the name.
    fn name(&self, name: &str, own: Option<&str>) -> bool {
        self.names
            .get(name)
            .is_some_and(|files| files.iter().any(|file| Some(file.as_str()) != own))
    }
}

/// What the declaration files a generator writes add: the components or functions used.
fn auto_imports(
    context: &Context,
    signature: &str,
    components: bool,
    contribution: &mut Contribution,
) {
    let declarations = generated(context, signature);
    if declarations.is_empty() {
        return;
    }
    let usage = Usage::of(context);
    for (declaration, source) in declarations {
        for (name, module) in declared_names(&source) {
            let target = Target::of(context, &declaration, &module);
            let used = match components {
                true => usage.tag(&name),
                false => usage.name(&name, target.file()),
            };
            if used {
                target.mark_used(contribution);
            }
        }
    }
}

/// `unplugin-vue-components`.
pub struct VueComponents;

impl Plugin for VueComponents {
    fn name(&self) -> &'static str {
        "unplugin-vue-components"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        auto_imports(
            context,
            "Generated by unplugin-vue-components",
            true,
            contribution,
        );
    }
}

/// `unplugin-auto-import`.
pub struct AutoImport;

impl Plugin for AutoImport {
    fn name(&self) -> &'static str {
        "unplugin-auto-import"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        auto_imports(
            context,
            "Generated by unplugin-auto-import",
            false,
            contribution,
        );
    }
}

/// `unplugin-vue-router`.
pub struct VueRouter;

impl Plugin for VueRouter {
    fn name(&self) -> &'static str {
        "unplugin-vue-router"
    }

    fn enabled(&self, context: &Context) -> bool {
        context.declared.contains(self.name())
            || (context.declared.contains("vue-router")
                && !generated(context, "Generated by vue-router").is_empty())
    }

    fn contribute(&self, _: &Context, contribution: &mut Contribution) {
        contribution
            .production
            .push("src/pages/**/*.{vue,md}".to_string());
    }
}

/// `unplugin-vue-markdown`.
pub struct VueMarkdown;

impl Plugin for VueMarkdown {
    fn name(&self) -> &'static str {
        "unplugin-vue-markdown"
    }

    fn contribute(&self, _: &Context, contribution: &mut Contribution) {
        contribution
            .compilers
            .insert("md".to_string(), Compiler(super::vitepress::markdown));
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::{declared_names, kebab};
    use serde_json::json;

    #[test]
    fn a_declaration_file_names_modules_by_type_or_by_reexport() {
        let source = "declare global {\n  const a: typeof import('./a')['a']\n  \
                      const b: typeof import(\"pkg/sub\").b\n}\n\
                      export { c, d as e, } from './cd'\nexport type { F } from 'types'\n";
        let names = declared_names(source);
        let found: Vec<(&str, &str)> = names
            .iter()
            .map(|(name, module)| (name.as_str(), module.as_str()))
            .collect();
        assert_eq!(
            found,
            [
                ("a", "./a"),
                ("b", "pkg/sub"),
                ("c", "./cd"),
                ("e", "./cd"),
                ("F", "types")
            ]
        );
        assert_eq!(kebab("TheHeader"), "the-header");
        assert_eq!(kebab("x"), "x");
    }

    #[test]
    fn a_component_is_used_by_its_tag_and_a_function_by_its_name_elsewhere() {
        let components = "// Generated by unplugin-vue-components\n\
            declare module 'vue' { export interface GlobalComponents {\n\
            A: typeof import('../src/components/A.vue')['default']\n\
            BItem: typeof import('./components/BItem.vue')['default']\n\
            C: typeof import('./components/C.vue')['default']\n\
            D: typeof import('./components/D.vue')['default']\n\
            Gone: typeof import('./components/Gone.vue')['default']\n\
            ElButton: typeof import('element-plus/es')['ElButton']\n\
            Unused: typeof import('./components/Unused.vue')['default']\n} }\n";
        let imports = "// Generated by unplugin-auto-import\ndeclare global {\n\
            const useA: typeof import('./src/use')['useA']\n\
            const useSelf: typeof import('./src/self')['useSelf']\n\
            const ref: typeof import('vue')['ref']\n}\n";
        let dir = project(&[
            ("src/components.d.ts", components),
            ("auto-imports.d.ts", imports),
            ("other.d.ts", "// Generated by unplugin-vue-components\n"),
            ("deep/x.d.ts", "// Generated by unplugin-auto-import\n"),
            (
                "src/components/A.vue",
                "<template><b-item/><LazyC/></template>",
            ),
            (
                "src/components/BItem.vue",
                "<template><lazy-d/><ElButton/></template>",
            ),
            ("src/components/C.vue", ""),
            ("src/components/D.vue", ""),
            ("src/components/Unused.vue", ""),
            ("src/use.ts", "export const useA = () => ref(1);"),
            ("src/self.ts", "export const useSelf = 1;"),
            (
                "src/App.vue",
                "<template><A /></template><script setup>useA()</script>",
            ),
            ("README.txt", "useSelf <Unused>"),
        ]);
        std::fs::write(dir.path().join("src/binary.ts"), [0xff, 0xfe]).unwrap();
        let packages = declared(&["unplugin-vue-components", "unplugin-auto-import"]);
        let found = setup(dir.path(), &packages, &json!({}));
        assert_eq!(
            found.production,
            strings(&[
                "src/components/A.vue",
                "src/components/BItem.vue",
                "src/components/C.vue",
                "src/components/D.vue",
                "src/use.ts",
            ])
        );
        assert_eq!(
            found.production_packages,
            declared(&["element-plus", "vue"])
        );
        let dir = project(&[]);
        let found = setup(dir.path(), &packages, &json!({}));
        assert!(found.production.is_empty());
    }

    #[test]
    fn pages_are_routes_and_markdown_pages_are_their_scripts() {
        let dir = project(&[(
            "src/typed-router.d.ts",
            "/* eslint-disable */\n// Generated by vue-router. !! DO NOT MODIFY !!\n",
        )]);
        let found = setup(dir.path(), &declared(&["vue-router"]), &json!({}));
        assert_eq!(found.production, strings(&["src/pages/**/*.{vue,md}"]));
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["vue-router"]), &json!({}));
        assert!(found.production.is_empty());
        let found = setup(
            dir.path(),
            &declared(&["unplugin-vue-markdown"]),
            &json!({}),
        );
        let compiled = found.compilers["md"].0("# A\n<script setup>\nimport x from 'y'\n</script>");
        assert!(compiled.source.contains("import x from 'y'"));
    }
}
