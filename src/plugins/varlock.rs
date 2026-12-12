//! Varlock: the comments at the top of its `.env` files (`.env.schema`, `.env.local`...)
//! hold decorators: `# @plugin(@varlock/1password-plugin)` loads a package (or a local file) in
//! production, and `# @import(./envs/)` reads more `.env` files. The files are those of the
//! package's folder, or of the `varlock.loadPath` of `package.json`. `varlock run -- <command>`
//! runs the command after it.

use std::path::{Path, PathBuf};

use super::{Context, Contribution, Plugin, names, normalize, source_file};

pub struct Varlock;

impl Plugin for Varlock {
    fn name(&self) -> &'static str {
        "varlock"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let commands = context.wrapped("varlock", &["run"], &[]);
        contribution
            .scripts
            .extend(commands.into_iter().map(|words| words.join(" ")));
        let mut paths = names(&context.manifest["varlock"]["loadPath"]);
        if paths.is_empty() {
            paths.push(".");
        }
        let mut queue: Vec<PathBuf> = paths
            .into_iter()
            .flat_map(|path| env_files(&context.root.join(path)))
            .collect();
        let root = sugomi_core::resolve::canonical(context.root);
        let mut read = Vec::new();
        while let Some(path) = queue.pop() {
            let Ok(path) = dunce::canonicalize(&path) else {
                continue;
            };
            if read.contains(&path) {
                continue;
            }
            let source = std::fs::read_to_string(&path).unwrap_or_default();
            read.push(path.clone());
            let folder = path.parent().unwrap_or(&root);
            for (name, descriptor) in decorators(&source) {
                let local = descriptor.starts_with('.') || descriptor.starts_with('/');
                match (name, local) {
                    ("plugin", false) => {
                        // `@varlock/1password-plugin@1.2.3`: the package, without its version.
                        let name = match descriptor[1..].find('@') {
                            Some(at) => &descriptor[..=at],
                            None => descriptor,
                        };
                        let package = sugomi_core::resolve::package_name(name);
                        contribution.production_packages.insert(package.to_string());
                    }
                    ("plugin", true) => {
                        let file = folder.join(descriptor);
                        let file = normalize(file.strip_prefix(&root).unwrap_or(&file));
                        contribution
                            .production
                            .extend(source_file(context.root, &file));
                    }
                    (_, true) => queue.extend(env_files(&folder.join(descriptor))),
                    // A package's `.env` files are its own.
                    _ => {}
                }
            }
        }
    }
}

/// The `.env` files a path names: itself, or those in it when it is a folder.
fn env_files(path: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(path) else {
        return vec![path.to_path_buf()];
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|file| {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            name == ".env" || name.starts_with(".env.")
        })
        .collect();
    files.sort();
    files
}

/// The `@plugin` and `@import` decorators of the comments at the top of a `.env` file, as
/// `(name, descriptor)`, without those turned off (`enabled=false`), those that depend on a
/// variable or name a URL. None when the file is turned off (`# @disable`).
fn decorators(source: &str) -> Vec<(&'static str, &str)> {
    let decorator =
        regex::Regex::new(r"@(plugin|import)\(([^)]*)\)").expect("the pattern compiles");
    let disable =
        regex::Regex::new(r"@disable(?:\s*=\s*true)?\s*(?:$|#)").expect("the pattern compiles");
    let comments = header(source);
    if comments.iter().any(|line| disable.is_match(line)) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for line in comments {
        for captures in decorator.captures_iter(line) {
            let name = match &captures[1] {
                "plugin" => "plugin",
                _ => "import",
            };
            let mut arguments = captures.get(2).map_or("", |m| m.as_str()).split(',');
            let descriptor = arguments
                .next()
                .unwrap_or_default()
                .trim()
                .trim_matches(['"', '\'', '`']);
            let off = arguments.any(|argument| argument.replace(' ', "") == "enabled=false");
            let dynamic = descriptor.contains('$') || descriptor.contains("//");
            if !off && !dynamic && !descriptor.is_empty() {
                found.push((name, descriptor));
            }
        }
    }
    found
}

/// The comments at the top of a `.env` file, up to its first item, without the block of
/// comments right above it (which belong to the item).
fn header(source: &str) -> Vec<&str> {
    let mut comments = Vec::new();
    let mut block = Vec::new();
    for line in source.trim_start_matches('\u{feff}').lines() {
        if line.trim().is_empty() {
            comments.append(&mut block);
            continue;
        }
        let Some(comment) = line.trim_start().strip_prefix('#') else {
            return comments;
        };
        let comment = comment.trim_start();
        // A divider (`# ---`) ends a block too.
        if comment.len() >= 3 && comment[..3].chars().all(|c| "-=*#".contains(c)) {
            comments.append(&mut block);
        } else {
            block.push(comment);
        }
    }
    comments.append(&mut block);
    comments
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::decorators;
    use serde_json::json;

    #[test]
    fn plugins_of_the_env_files_and_those_they_import_are_used() {
        let dir = project(&[
            (
                ".env.schema",
                "# @plugin(@varlock/1password-plugin@1.0.0)\n# @import(./envs/)\n# @import(./gone.env)\n# @import(other-package)\n\
                 # @defaultRequired=false\n# ---\n\n# the key\n# @plugin(ignored)\nKEY=\n",
            ),
            (
                "envs/.env.shared",
                "# @plugin(../plugins/custom.js)\n# @import(../.env.schema)\n",
            ),
            ("envs/readme.md", "# @plugin(not-read)\n"),
            ("plugins/custom.ts", ""),
        ]);
        let manifest = json!({ "scripts": { "start": "varlock run -- node server.js", "load": "varlock load" } });
        let found = setup(dir.path(), &declared(&["varlock"]), &manifest);
        assert_eq!(
            found.production_packages,
            declared(&["@varlock/1password-plugin"])
        );
        assert_eq!(found.production, strings(&["plugins/custom.ts"]));
        assert_eq!(found.scripts, strings(&["node server.js"]));
    }

    #[test]
    fn the_load_path_of_package_json_is_read() {
        let dir = project(&[
            ("config/.env", "# @plugin(@varlock/a)\n"),
            (".env", "# @plugin(@varlock/b)\n"),
        ]);
        let manifest = json!({ "varlock": { "loadPath": "./config/" } });
        let found = setup(dir.path(), &declared(&["varlock"]), &manifest);
        assert_eq!(found.production_packages, declared(&["@varlock/a"]));
    }

    #[test]
    fn decorators_turned_off_dynamic_or_in_a_disabled_file_are_left_out() {
        let source = "\u{feff}# @plugin('@a/b', enabled = false) @plugin(\"c\")\n\
                      # @plugin(${X}) @import(https://x.dev/.env) @import()\n";
        assert_eq!(decorators(source), [("plugin", "c")]);
        assert!(decorators("# @disable\n# @plugin(a)\n").is_empty());
        assert!(decorators("# @disable=true # off\n# @plugin(a)\n").is_empty());
        assert_eq!(
            decorators("# @disable=false\n# @plugin(a)\n"),
            [("plugin", "a")]
        );
    }
}
