//! `prunr fix --format`: the project's own formatter, run on the files `fix` changed so they keep
//! the project's style. Biome or Prettier, installed in `node_modules`, run by Node.js from the
//! script their `bin` names.

use std::path::{Path, PathBuf};

/// The formatters `--format` looks for, in order: the package, and the arguments before the
/// files.
const FORMATTERS: &[(&str, &[&str])] = &[
    ("@biomejs/biome", &["format", "--write"]),
    ("prettier", &["--write"]),
];

/// An installed formatter: its package, the script its `bin` names, and its arguments.
pub struct Formatter {
    pub package: &'static str,
    pub script: PathBuf,
    pub args: &'static [&'static str],
}

/// The first formatter installed in the project at `root`.
pub fn find(root: &Path) -> Option<Formatter> {
    FORMATTERS.iter().find_map(|(package, args)| {
        let folder = root.join("node_modules").join(package);
        let manifest: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(folder.join("package.json")).ok()?)
                .ok()?;
        let bin = match &manifest["bin"] {
            serde_json::Value::Object(bins) => bins.values().next()?.as_str()?,
            bin => bin.as_str()?,
        };
        Some(Formatter {
            package,
            script: folder.join(bin),
            args,
        })
    })
}

/// Runs `formatter` on `files`, relative to `root`, with Node.js (`node`).
pub fn run(node: &str, formatter: &Formatter, root: &Path, files: &[String]) -> Result<(), String> {
    let run = std::process::Command::new(node)
        .arg(&formatter.script)
        .args(formatter.args)
        .args(files)
        .current_dir(root)
        .output();
    let output = match run {
        Ok(output) => output,
        Err(e) => return Err(format!("cannot run {node}: {e}")),
    };
    match output.status.success() {
        true => Ok(()),
        false => Err(format!(
            "{} failed: {}",
            formatter.package,
            String::from_utf8_lossy(&output.stderr).trim()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn install(root: &Path, package: &str, manifest: &str) {
        let folder = root.join("node_modules").join(package);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("package.json"), manifest).unwrap();
    }

    #[test]
    fn without_node_the_formatter_cannot_run() {
        let formatter = Formatter {
            package: "prettier",
            script: PathBuf::from("x.js"),
            args: &[],
        };
        let error = run("prunr-no-such-node", &formatter, Path::new("."), &[]).unwrap_err();
        assert!(error.starts_with("cannot run"), "{error}");
    }

    #[test]
    fn biome_comes_before_prettier_and_a_package_without_a_bin_is_skipped() {
        let dir = tempfile::tempdir().unwrap();
        assert!(find(dir.path()).is_none());
        install(
            dir.path(),
            "prettier",
            r#"{ "bin": { "prettier": "./bin/prettier.cjs" } }"#,
        );
        install(
            dir.path(),
            "@biomejs/biome",
            r#"{ "name": "@biomejs/biome" }"#,
        );
        let found = find(dir.path()).unwrap();
        assert_eq!(found.package, "prettier");
        assert_eq!(found.args, ["--write"]);
        assert!(found.script.ends_with("prettier/./bin/prettier.cjs"));
        install(
            dir.path(),
            "@biomejs/biome",
            r#"{ "bin": { "biome": "bin/biome" } }"#,
        );
        assert_eq!(find(dir.path()).unwrap().package, "@biomejs/biome");
        for broken in ["{", r#"{ "bin": {} }"#, r#"{ "bin": { "biome": 1 } }"#] {
            install(dir.path(), "@biomejs/biome", broken);
            assert_eq!(find(dir.path()).unwrap().package, "prettier");
        }
    }
}
