//! The variables a `.env.example` documents, each with the line it is on.

/// A variable the example documents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Documented {
    pub name: String,
    /// From 1.
    pub line: u32,
}

/// The variables `text` documents, in order, each once.
///
/// A line documents a variable when it assigns one (`NAME=value`, `export NAME=value`), or when
/// it is a comment that does (`# NAME=`): an optional variable, documented but left unset. The
/// lines of a quoted value that spans several lines are part of that value.
pub fn parse(text: &str) -> Vec<Documented> {
    let mut found: Vec<Documented> = Vec::new();
    // The quote of a value that an earlier line opened and did not close.
    let mut open: Option<char> = None;
    for (index, line) in text.lines().enumerate() {
        if let Some(quote) = open {
            if closes(line, quote) {
                open = None;
            }
            continue;
        }
        let line = line.trim_start();
        let (commented, rest) = match line.strip_prefix('#') {
            Some(rest) => (true, rest.trim_start()),
            None => (false, line),
        };
        let rest = rest
            .strip_prefix("export")
            .filter(|after| after.starts_with([' ', '\t']))
            .map_or(rest, str::trim_start);
        let Some((name, value)) = rest.split_once('=') else {
            continue;
        };
        let name = name.trim_end();
        if !is_name(name) {
            continue;
        }
        if !commented {
            open = opens(value.trim_start());
        }
        if !found.iter().any(|documented| documented.name == name) {
            found.push(Documented {
                name: name.to_string(),
                line: index as u32 + 1,
            });
        }
    }
    found
}

/// A name a shell can export: a letter or `_`, then letters, digits and `_`.
fn is_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The quote a value opens and leaves open at the end of its line, if any.
fn opens(value: &str) -> Option<char> {
    let quote = value
        .chars()
        .next()
        .filter(|c| matches!(c, '"' | '\'' | '`'))?;
    match closes(&value[1..], quote) {
        true => None,
        false => Some(quote),
    }
}

/// Whether `text` has the closing `quote`; in double quotes, `\"` does not close.
fn closes(text: &str, quote: char) -> bool {
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\\' && quote == '"' {
            chars.next();
        } else if c == quote {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<(String, u32)> {
        parse(text)
            .into_iter()
            .map(|documented| (documented.name, documented.line))
            .collect()
    }

    fn expected(items: &[(&str, u32)]) -> Vec<(String, u32)> {
        items
            .iter()
            .map(|(name, line)| (name.to_string(), *line))
            .collect()
    }

    #[test]
    fn each_assignment_is_a_variable_on_its_line() {
        let text = "# The database\nDATABASE_URL=postgres://localhost/app\n\nPORT=3000\nEMPTY=\n";
        assert_eq!(
            names(text),
            expected(&[("DATABASE_URL", 2), ("PORT", 4), ("EMPTY", 5)])
        );
    }

    #[test]
    fn export_and_spaces_around_the_name_are_allowed() {
        let text = "export API_KEY=abc\n  TIMEOUT = 10\r\nexport\tREGION=eu\n";
        assert_eq!(
            names(text),
            expected(&[("API_KEY", 1), ("TIMEOUT", 2), ("REGION", 3)])
        );
    }

    #[test]
    fn a_commented_out_assignment_documents_an_optional_variable() {
        let text = "# SENTRY_DSN=\n#DEBUG=true\n# Set PORT=3000 to change the port\n# just prose\n";
        assert_eq!(names(text), expected(&[("SENTRY_DSN", 1), ("DEBUG", 2)]));
    }

    #[test]
    fn the_lines_of_a_quoted_value_are_not_variables() {
        let text = "KEY=\"-----BEGIN KEY-----\nNOT_A_VAR=1\n-----END KEY-----\"\nAFTER=1\n\
                    SINGLE='a\nALSO_NOT=2'\nESCAPED=\"a \\\" B=1\"\nLAST=1\n";
        assert_eq!(
            names(text),
            expected(&[
                ("KEY", 1),
                ("AFTER", 4),
                ("SINGLE", 5),
                ("ESCAPED", 7),
                ("LAST", 8)
            ])
        );
    }

    #[test]
    fn a_variable_documented_twice_is_kept_at_its_first_line() {
        assert_eq!(names("A=1\nB=2\nA=3\n"), expected(&[("A", 1), ("B", 2)]));
    }

    #[test]
    fn lines_that_assign_no_valid_name_are_skipped() {
        let text = "just text\n=value\n1ABC=x\nWITH SPACE=1\nOK_1=1\n";
        assert_eq!(names(text), expected(&[("OK_1", 5)]));
    }
}
