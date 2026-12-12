//! `@sveltejs/package` (`svelte-package`) builds a library from `src/lib/` (or the `-i`/`--input`
//! of the script that runs it) into `dist/` (or `-o`/`--output`). What a published package
//! exposes from the output (`exports`, `svelte`, `main`, `module` of `package.json`) is in the
//! input: those files are its entries (`dist/index.js` is `src/lib/index.ts`). A script that
//! runs `svelte-package` uses the package.

use std::path::Path;

use serde_json::Value;

use super::{Context, Contribution, Plugin};

pub struct SveltePackage;

impl Plugin for SveltePackage {
    fn name(&self) -> &'static str {
        "@sveltejs/package"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        if context.manifest["private"] == true {
            return;
        }
        let mut builds: Vec<(String, String)> = context
            .arguments("svelte-package")
            .iter()
            .map(|arguments| build(arguments))
            .collect();
        match builds.is_empty() {
            true => builds.push(("src/lib".to_string(), "dist".to_string())),
            false => {
                contribution.packages.insert(self.name().to_string());
            }
        }
        let manifest = context.manifest;
        let mut exposed = strings(&manifest["exports"]);
        for key in ["svelte", "main", "module"] {
            exposed.extend(manifest[key].as_str());
        }
        for path in exposed {
            let path = super::normalize(Path::new(path));
            for (input, output) in &builds {
                let Some(rest) = path.strip_prefix(&format!("{output}/")) else {
                    continue;
                };
                if let Some(file) = super::source_file(context.root, &format!("{input}/{rest}")) {
                    contribution.production.push(globset::escape(&file));
                }
            }
        }
    }
}

/// The input and output folders of a run of `svelte-package`.
fn build(arguments: &[String]) -> (String, String) {
    let mut input = "src/lib".to_string();
    let mut output = "dist".to_string();
    let mut words = arguments.iter();
    while let Some(word) = words.next() {
        let (flag, value) = match word.split_once('=') {
            Some((flag, value)) => (flag, Some(value.to_string())),
            None => (word.as_str(), None),
        };
        let target = match flag {
            "-i" | "--input" => &mut input,
            "-o" | "--output" => &mut output,
            _ => continue,
        };
        if let Some(value) = value.or_else(|| words.next().cloned()) {
            *target = super::normalize(Path::new(&value));
        }
    }
    (input, output)
}

/// Every string in a value, at any depth.
fn strings(value: &Value) -> Vec<&str> {
    match value {
        Value::String(text) => vec![text.as_str()],
        Value::Array(items) => items.iter().flat_map(strings).collect(),
        Value::Object(object) => object.values().flat_map(strings).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::build;
    use serde_json::json;

    #[test]
    fn what_the_output_exposes_is_in_the_input() {
        let dir = project(&[
            ("src/lib/index.ts", ""),
            ("src/lib/Button.svelte", ""),
            ("lib/a.js", ""),
        ]);
        let manifest = json!({
            "exports": { ".": { "types": "./dist/index.d.ts", "svelte": "./dist/index.js" }, "./Button.svelte": "./dist/Button.svelte", "./gone": "./dist/gone.js", "./other": "./other/x.js", "./n": 1, "./z": ["./dist/Button.svelte"] },
            "svelte": "./dist/index.js",
        });
        let found = setup(dir.path(), &declared(&["@sveltejs/package"]), &manifest);
        assert_eq!(
            found.production,
            strings(&[
                "src/lib/index.ts",
                "src/lib/Button.svelte",
                "src/lib/Button.svelte",
                "src/lib/index.ts"
            ])
        );
        let manifest = json!({
            "scripts": { "package": "svelte-package -i lib --output=out" },
            "main": "./out/a.js",
        });
        let found = setup(dir.path(), &declared(&["@sveltejs/package"]), &manifest);
        assert_eq!(found.production, strings(&["lib/a.js"]));
        assert_eq!(found.packages, declared(&["@sveltejs/package"]));
        let manifest = json!({ "private": true, "main": "./dist/index.js" });
        let found = setup(dir.path(), &declared(&["@sveltejs/package"]), &manifest);
        assert!(found.production.is_empty());
    }

    #[test]
    fn the_folders_come_from_the_flags() {
        let words = |text: &str| -> Vec<String> { text.split(' ').map(String::from).collect() };
        assert_eq!(
            build(&words("-w -i ./src/components/ -o")),
            ("src/components".to_string(), "dist".to_string())
        );
    }
}
