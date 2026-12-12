//! `envdrift [--example <file>] [--json | --github]`, `envdrift --help` and `envdrift --version`.

use std::cell::OnceCell;
use std::io::Write;
use std::path::{Path, PathBuf};

use rayon::prelude::*;
use sugomi_core::source::{EXTENSIONS, is_declaration};

use crate::detect::{Use, uses};
use crate::drift::drift;
use crate::example;
use crate::report;

pub const USAGE: &str =
    "usage: envdrift [--example <file>] [--json | --github] | envdrift --help | envdrift --version";

const HELP: &str = "envdrift finds the drift between the environment variables a project's code \
reads and the ones its .env.example documents.

  --example <file>  the file that documents them (default: .env.example, .env.sample or
                    .env.template)
  --json            print the drift as JSON
  --github          print GitHub Actions annotations

Exit code: 0 without drift, 1 with missing or orphan variables, 2 on an error.";

/// The files that document the environment, in the order they are looked for.
const EXAMPLES: &[&str] = &[".env.example", ".env.sample", ".env.template"];

/// Files that name variables without using them: lockfiles list package names.
const LOCKFILES: &[&str] = &[
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "bun.lock",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Human,
    Json,
    Github,
}

struct Options<'a> {
    example: Option<&'a str>,
    format: Format,
}

/// The options in `args`, or `None` when they are not valid.
fn options(args: &[String]) -> Option<Options<'_>> {
    let mut options = Options {
        example: None,
        format: Format::Human,
    };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let format = match arg.as_str() {
            "--example" => {
                options.example = Some(args.next()?);
                continue;
            }
            "--json" => Format::Json,
            "--github" => Format::Github,
            _ => return None,
        };
        if options.format != Format::Human {
            return None;
        }
        options.format = format;
    }
    Some(options)
}

/// Runs envdrift in `root` with `args`; its exit code: 0 without drift, 1 with drift, 2 on an
/// error. `color` paints the output for a terminal.
pub fn run(
    args: &[String],
    root: &Path,
    color: bool,
    out: &mut impl Write,
    err: &mut impl Write,
) -> u8 {
    match args {
        [arg] if arg == "--help" => {
            let _ = writeln!(out, "{HELP}\n\n{USAGE}");
            0
        }
        [arg] if arg == "--version" => {
            let _ = writeln!(out, "envdrift {}", env!("CARGO_PKG_VERSION"));
            0
        }
        _ => {
            let Some(options) = options(args) else {
                let _ = writeln!(err, "{USAGE}");
                return 2;
            };
            match check(root, &options, color, err) {
                Ok((text, drifted)) => {
                    let _ = out.write_all(text.as_bytes());
                    u8::from(drifted)
                }
                Err(message) => {
                    let _ = writeln!(err, "envdrift: {message}");
                    2
                }
            }
        }
    }
}

/// The report of the drift in `root`, and whether there is any: a variable missing or orphan.
fn check(
    root: &Path,
    options: &Options,
    color: bool,
    err: &mut impl Write,
) -> Result<(String, bool), String> {
    let (example_name, text) = find_example(root, options.example)?;
    let documented = example::parse(&text);
    let relative = |path: &Path| {
        path.strip_prefix(root)
            .expect("walked files are under the root")
            .to_string_lossy()
            .replace('\\', "/")
    };
    let (sources, others): (Vec<PathBuf>, Vec<PathBuf>) = sugomi_core::walk::files(root)
        .into_iter()
        .partition(|path| is_source(path));
    let analyzed: Vec<(String, Result<Vec<Use>, String>)> = sources
        .par_iter()
        .map(|path| {
            let source = std::fs::read_to_string(path).unwrap_or_default();
            (relative(path), uses(&source, path))
        })
        .collect();
    let mut read = Vec::new();
    for (file, found) in analyzed {
        match found {
            Ok(found) => read.push((file, found)),
            Err(message) => {
                let _ = writeln!(
                    err,
                    "envdrift: skipped {file}, which does not parse: {message}"
                );
            }
        }
    }
    // The other files are read only when a documented variable is read by no code.
    let texts = OnceCell::new();
    let mentioned = |name: &str| {
        texts
            .get_or_init(|| {
                others
                    .iter()
                    .filter(|path| relative(path) != example_name && names_variables(path))
                    .filter_map(|path| std::fs::read_to_string(path).ok())
                    .collect::<Vec<String>>()
            })
            .iter()
            .any(|text| mentions(text, name))
    };
    let drift = drift(&documented, &read, &mentioned);
    let drifted = !drift.missing.is_empty() || !drift.orphans.is_empty();
    let text = match options.format {
        Format::Human => report::human(&drift, &example_name, color),
        Format::Json => report::json(&drift, &example_name),
        Format::Github => report::github(&drift, &example_name),
    };
    Ok((text, drifted))
}

/// The example `--example` names, or the first of `EXAMPLES` there is: its name and its text.
fn find_example(root: &Path, named: Option<&str>) -> Result<(String, String), String> {
    match named {
        Some(name) => std::fs::read_to_string(root.join(name))
            .map(|text| (name.to_string(), text))
            .map_err(|error| format!("cannot read {name}: {error}")),
        None => EXAMPLES
            .iter()
            .find_map(|name| {
                let text = std::fs::read_to_string(root.join(name)).ok()?;
                Some((name.to_string(), text))
            })
            .ok_or_else(|| {
                "no example of the environment here: looked for .env.example, .env.sample and \
                 .env.template; name another with --example <file>"
                    .to_string()
            }),
    }
}

/// A JavaScript or TypeScript source, not a declaration file.
fn is_source(path: &Path) -> bool {
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    EXTENSIONS.contains(&extension) && !is_declaration(path)
}

/// Whether a file that is not code can use a variable by its name: a `docker-compose.yml`, a CI
/// workflow, a shell script. Not the other env files, the docs or a lockfile.
fn names_variables(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    !name.starts_with(".env")
        && !matches!(extension, "md" | "mdx")
        && !LOCKFILES.contains(&name.as_ref())
}

/// Whether `text` has `name` as a whole word.
fn mentions(text: &str, name: &str) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    text.match_indices(name).any(|(start, _)| {
        let before = text[..start].chars().next_back();
        let after = text[start + name.len()..].chars().next();
        !before.is_some_and(word) && !after.is_some_and(word)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mention_is_a_whole_word() {
        assert!(mentions(
            "POSTGRES_PASSWORD: ${POSTGRES_PASSWORD}",
            "POSTGRES_PASSWORD"
        ));
        assert!(mentions("TOKEN", "TOKEN"));
        assert!(!mentions("API_TOKEN=1 TOKENS", "TOKEN"));
    }

    #[test]
    fn docs_env_files_and_lockfiles_do_not_use_variables() {
        for path in [".env", ".env.local", "README.md", "docs/a.mdx", "yarn.lock"] {
            assert!(!names_variables(Path::new(path)), "{path}");
        }
        for path in [
            "docker-compose.yml",
            "Dockerfile",
            ".github/workflows/ci.yml",
        ] {
            assert!(names_variables(Path::new(path)), "{path}");
        }
    }
}
