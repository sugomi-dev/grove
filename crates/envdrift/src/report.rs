//! How the drift is printed: for people, as JSON, or as GitHub annotations.

use serde_json::json;
use sugomi_core::github::{data, property};

use crate::drift::{Drift, Location};

const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const RED: &str = "\x1b[31m";
const GREEN: &str = "\x1b[32m";
const BOLD_RED: &str = "\x1b[1;31m";
const BOLD_YELLOW: &str = "\x1b[1;33m";
const YELLOW: &str = "\x1b[33m";

/// `text` in the ANSI `style`, when `color`.
fn paint(text: &str, style: &str, color: bool) -> String {
    match color {
        true => format!("{style}{text}{RESET}"),
        false => text.to_string(),
    }
}

fn place(location: &Location) -> String {
    format!("{}:{}:{}", location.file, location.line, location.column)
}

/// The drift for a terminal, with ANSI colors when `color`.
pub fn human(drift: &Drift, example: &str, color: bool) -> String {
    if is_clean(drift) {
        let mark = match color {
            true => format!("{} ", paint("✓", GREEN, true)),
            false => String::new(),
        };
        return format!("{mark}{}\n", clean_sentence(drift, example));
    }
    // The names of both lists line up in one column.
    let width = drift
        .missing
        .keys()
        .chain(drift.orphans.iter().map(|orphan| &orphan.name))
        .map(|name| name.chars().count())
        .max()
        .unwrap_or(0);
    let name = |name: &str| {
        let padding = " ".repeat(width - name.chars().count());
        format!("{}{padding}", paint(name, BOLD, color))
    };
    let mut sections = Vec::new();
    if !drift.missing.is_empty() {
        let title = format!("Missing from {example}");
        let mut section = format!(
            "{}: read by the code, not documented\n",
            paint(&title, BOLD_RED, color)
        );
        for (variable, reads) in &drift.missing {
            for (index, read) in reads.iter().enumerate() {
                let label = match index {
                    0 => name(variable),
                    _ => " ".repeat(width),
                };
                let read = paint(&place(read), DIM, color);
                section.push_str(&format!("  {label}  {read}\n"));
            }
        }
        sections.push(section);
    }
    if !drift.orphans.is_empty() {
        let title = format!("Orphans in {example}");
        let mut section = format!(
            "{}: documented, read by nothing\n",
            paint(&title, BOLD_YELLOW, color)
        );
        for orphan in &drift.orphans {
            let line = paint(&format!("{example}:{}", orphan.line), DIM, color);
            section.push_str(&format!("  {}  {line}\n", name(&orphan.name)));
        }
        sections.push(section);
    }
    if !drift.unresolved.is_empty() {
        let mut section = format!(
            "{}: a name only known at runtime\n",
            paint("Unresolvable", BOLD_YELLOW, color)
        );
        for (location, source) in &drift.unresolved {
            let location = paint(&place(location), DIM, color);
            section.push_str(&format!("  {location}  {source}\n"));
        }
        sections.push(section);
    }
    let style = match drift.missing.is_empty() && drift.orphans.is_empty() {
        true => YELLOW,
        false => RED,
    };
    sections.push(format!("{}\n", paint(&summary(drift), style, color)));
    sections.join("\n")
}

/// Nothing missing, no orphan, nothing unresolvable.
fn is_clean(drift: &Drift) -> bool {
    drift.missing.is_empty() && drift.orphans.is_empty() && drift.unresolved.is_empty()
}

fn clean_sentence(drift: &Drift, example: &str) -> String {
    format!(
        "No drift: the {} of {example} are the ones the code reads.",
        count(drift.documented, "variable", "variables")
    )
}

fn count(n: usize, singular: &str, plural: &str) -> String {
    match n {
        1 => format!("1 {singular}"),
        n => format!("{n} {plural}"),
    }
}

/// `2 missing, 1 orphan, 1 unresolvable`, or `No drift, 1 unresolvable`.
fn summary(drift: &Drift) -> String {
    let mut parts = Vec::new();
    if drift.missing.is_empty() && drift.orphans.is_empty() {
        parts.push("No drift".to_string());
    }
    if !drift.missing.is_empty() {
        parts.push(format!("{} missing", drift.missing.len()));
    }
    if !drift.orphans.is_empty() {
        parts.push(count(drift.orphans.len(), "orphan", "orphans"));
    }
    if !drift.unresolved.is_empty() {
        parts.push(format!("{} unresolvable", drift.unresolved.len()));
    }
    parts.join(", ")
}

fn position(location: &Location) -> serde_json::Value {
    json!({"file": location.file, "line": location.line, "column": location.column})
}

/// The drift as JSON.
pub fn json(drift: &Drift, example: &str) -> String {
    let missing: Vec<_> = drift
        .missing
        .iter()
        .map(|(name, reads)| {
            json!({"name": name, "reads": reads.iter().map(position).collect::<Vec<_>>()})
        })
        .collect();
    let orphans: Vec<_> = drift
        .orphans
        .iter()
        .map(|orphan| json!({"name": orphan.name, "line": orphan.line}))
        .collect();
    let unresolved: Vec<_> = drift
        .unresolved
        .iter()
        .map(|(location, source)| {
            let mut value = position(location);
            value["source"] = json!(source);
            value
        })
        .collect();
    let value = json!({
        "example": example,
        "missing": missing,
        "orphans": orphans,
        "unresolved": unresolved,
    });
    format!("{value:#}\n")
}

fn annotation(level: &str, location: &Location, title: &str, message: &str) -> String {
    format!(
        "::{level} file={},line={},col={},title={}::{}\n",
        property(&location.file),
        location.line,
        location.column,
        property(title),
        data(message)
    )
}

/// The drift as GitHub Actions annotations on the lines it is about, then the summary.
pub fn github(drift: &Drift, example: &str) -> String {
    if is_clean(drift) {
        return format!("{}\n", clean_sentence(drift, example));
    }
    let mut out = String::new();
    for (name, reads) in &drift.missing {
        let message = format!("{name} is read here but {example} does not document it");
        for read in reads {
            out.push_str(&annotation("error", read, "missing variable", &message));
        }
    }
    for orphan in &drift.orphans {
        out.push_str(&format!(
            "::warning file={},line={},title={}::{}\n",
            property(example),
            orphan.line,
            property("orphan variable"),
            data(&format!(
                "{} is documented but nothing reads it",
                orphan.name
            ))
        ));
    }
    for (location, source) in &drift.unresolved {
        let message = format!("{source} reads a variable whose name is only known at runtime");
        out.push_str(&annotation(
            "warning",
            location,
            "unresolvable variable",
            &message,
        ));
    }
    out + &summary(drift) + "\n"
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::drift::Location;
    use crate::example::Documented;

    fn at(file: &str, line: u32, column: u32) -> Location {
        Location {
            file: file.into(),
            line,
            column,
        }
    }

    fn drifted() -> Drift {
        Drift {
            missing: BTreeMap::from([
                (
                    "DATABASE_URL".to_string(),
                    vec![at("src/db.js", 3, 13), at("src/worker.js", 10, 5)],
                ),
                ("SENTRY_DSN".to_string(), vec![at("src/sentry.ts", 1, 20)]),
            ]),
            orphans: vec![Documented {
                name: "LEGACY_TOKEN".into(),
                line: 7,
            }],
            unresolved: vec![(at("src/config.js", 12, 10), "process.env[key]".into())],
            used: 4,
            documented: 3,
        }
    }

    fn clean() -> Drift {
        Drift {
            used: 2,
            documented: 2,
            ..Drift::default()
        }
    }

    #[test]
    fn people_see_each_kind_of_drift_with_where_it_is_and_a_summary() {
        assert_eq!(
            human(&drifted(), ".env.example", false),
            "\
Missing from .env.example: read by the code, not documented
  DATABASE_URL  src/db.js:3:13
                src/worker.js:10:5
  SENTRY_DSN    src/sentry.ts:1:20

Orphans in .env.example: documented, read by nothing
  LEGACY_TOKEN  .env.example:7

Unresolvable: a name only known at runtime
  src/config.js:12:10  process.env[key]

2 missing, 1 orphan, 1 unresolvable
"
        );
    }

    #[test]
    fn a_clean_project_says_so_and_only_unresolvable_reads_are_no_drift() {
        assert_eq!(
            human(&clean(), ".env.example", false),
            "No drift: the 2 variables of .env.example are the ones the code reads.\n"
        );
        let unresolved = Drift {
            unresolved: vec![(at("a.js", 1, 1), "process.env[k]".into())],
            ..clean()
        };
        assert_eq!(
            human(&unresolved, ".env.example", false),
            "\
Unresolvable: a name only known at runtime
  a.js:1:1  process.env[k]

No drift, 1 unresolvable
"
        );
    }

    #[test]
    fn a_kind_of_drift_that_is_not_there_has_no_section() {
        let orphan_only = Drift {
            orphans: vec![Documented {
                name: "OLD".into(),
                line: 2,
            }],
            ..clean()
        };
        assert_eq!(
            human(&orphan_only, ".env.example", false),
            "\
Orphans in .env.example: documented, read by nothing
  OLD  .env.example:2

1 orphan
"
        );
    }

    #[test]
    fn colors_mark_the_sections_names_and_places() {
        let painted = human(&drifted(), ".env.example", true);
        assert!(painted.contains("\x1b[1;31mMissing from .env.example\x1b[0m"));
        assert!(painted.contains("\x1b[1;33mOrphans in .env.example\x1b[0m"));
        assert!(painted.contains("\x1b[1mDATABASE_URL\x1b[0m  \x1b[2msrc/db.js:3:13\x1b[0m"));
        assert!(painted.ends_with("\x1b[31m2 missing, 1 orphan, 1 unresolvable\x1b[0m\n"));
        assert_eq!(
            human(&clean(), ".env.example", true),
            "\x1b[32m✓\x1b[0m No drift: the 2 variables of .env.example are the ones the code \
             reads.\n"
        );
    }

    #[test]
    fn json_has_every_read_and_documented_line() {
        let value: serde_json::Value =
            serde_json::from_str(&json(&drifted(), ".env.example")).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "example": ".env.example",
                "missing": [
                    {"name": "DATABASE_URL", "reads": [
                        {"file": "src/db.js", "line": 3, "column": 13},
                        {"file": "src/worker.js", "line": 10, "column": 5}
                    ]},
                    {"name": "SENTRY_DSN", "reads": [
                        {"file": "src/sentry.ts", "line": 1, "column": 20}
                    ]}
                ],
                "orphans": [{"name": "LEGACY_TOKEN", "line": 7}],
                "unresolved": [
                    {"file": "src/config.js", "line": 12, "column": 10, "source": "process.env[key]"}
                ]
            })
        );
    }

    #[test]
    fn github_annotates_each_read_and_each_orphan_line() {
        assert_eq!(
            github(&drifted(), ".env.example"),
            "\
::error file=src/db.js,line=3,col=13,title=missing variable::DATABASE_URL is read here but .env.example does not document it
::error file=src/worker.js,line=10,col=5,title=missing variable::DATABASE_URL is read here but .env.example does not document it
::error file=src/sentry.ts,line=1,col=20,title=missing variable::SENTRY_DSN is read here but .env.example does not document it
::warning file=.env.example,line=7,title=orphan variable::LEGACY_TOKEN is documented but nothing reads it
::warning file=src/config.js,line=12,col=10,title=unresolvable variable::process.env[key] reads a variable whose name is only known at runtime
2 missing, 1 orphan, 1 unresolvable
"
        );
        assert_eq!(
            github(&clean(), "config/.env.example"),
            "No drift: the 2 variables of config/.env.example are the ones the code reads.\n"
        );
    }
}
