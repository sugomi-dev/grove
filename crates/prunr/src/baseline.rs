//! The baseline: findings a project already had when it adopted prunr. They do not fail the
//! check; a new finding does, and so does an entry that is no longer found, so the list only
//! shrinks.

use std::path::Path;

use crate::checks::Finding;
use crate::config::Rules;

/// The findings in the baseline file at `path`; none when it does not exist yet.
pub fn read(path: &Path) -> Result<Vec<Finding>, String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Ok(Vec::new());
    };
    serde_json::from_str(&text).map_err(|e| format!("invalid baseline {}: {e}", name(path)))
}

fn name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Writes the findings that are errors under `rules`, sorted, so the file is the same for the
/// same findings.
pub fn write(path: &Path, findings: &[Finding], rules: &Rules) -> Result<usize, String> {
    let mut errors: Vec<&Finding> = findings
        .iter()
        .filter(|f| !f.is_warning_under(rules))
        .collect();
    errors.sort();
    let text = serde_json::to_string_pretty(&errors).expect("findings serialize") + "\n";
    std::fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", name(path)))?;
    Ok(errors.len())
}

/// Findings split against the baseline.
#[derive(Debug, PartialEq, Eq)]
pub struct Diff {
    /// Findings the baseline does not list.
    pub fresh: Vec<Finding>,
    /// Baseline entries no longer found.
    pub stale: Vec<Finding>,
}

pub fn diff(findings: Vec<Finding>, known: &[Finding]) -> Diff {
    let stale = known
        .iter()
        .filter(|entry| !findings.contains(entry))
        .cloned()
        .collect();
    let fresh = findings
        .into_iter()
        .filter(|finding| !known.contains(finding))
        .collect();
    Diff { fresh, stale }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn export(file: &str, symbol: &str) -> Finding {
        Finding::UnusedExport {
            file: file.into(),
            symbol: symbol.into(),
            test_only: false,
        }
    }

    fn warning() -> Finding {
        Finding::UnresolvedRequire {
            file: "index.js".into(),
            specifier: "require(name)".into(),
        }
    }

    #[test]
    fn a_missing_baseline_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read(&dir.path().join("baseline.json")), Ok(vec![]));
    }

    #[test]
    fn it_writes_errors_only_sorted_and_reads_them_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("baseline.json");
        let findings = [export("b.js", "x"), warning(), export("a.js", "y")];
        assert_eq!(write(&path, &findings, &Rules::default()), Ok(2));
        assert_eq!(
            read(&path),
            Ok(vec![export("a.js", "y"), export("b.js", "x")])
        );
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.starts_with("[\n  {\n    \"kind\": \"unused-export\""),
            "{text}"
        );
        assert!(text.ends_with("]\n"), "{text}");
    }

    #[test]
    fn writing_the_same_findings_twice_gives_the_same_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("baseline.json");
        write(
            &path,
            &[export("a.js", "y"), export("b.js", "x")],
            &Rules::default(),
        )
        .unwrap();
        let first = std::fs::read(&path).unwrap();
        write(
            &path,
            &[export("b.js", "x"), export("a.js", "y")],
            &Rules::default(),
        )
        .unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), first);
    }

    #[test]
    fn an_invalid_baseline_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("baseline.json");
        std::fs::write(&path, "{ nope").unwrap();
        let error = read(&path).unwrap_err();
        assert!(
            error.starts_with("invalid baseline baseline.json: "),
            "{error}"
        );
    }

    #[test]
    fn a_baseline_it_cannot_write_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("missing-dir/baseline.json");
        assert!(write(&path, &[], &Rules::default()).is_err());
    }

    #[test]
    fn known_findings_pass_new_ones_fail_and_fixed_ones_are_stale() {
        let known = [export("a.js", "known"), export("a.js", "fixed")];
        let findings = vec![export("a.js", "known"), export("a.js", "new"), warning()];
        assert_eq!(
            diff(findings, &known),
            Diff {
                fresh: vec![export("a.js", "new"), warning()],
                stale: vec![export("a.js", "fixed")],
            }
        );
    }
}
