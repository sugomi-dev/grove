//! What one diagram shows: written in its marker (`<!-- modmap:start src depth=2 -->`) or as
//! flags (`--depth 2`).

/// What one diagram shows.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Options {
    /// The folder drawn, relative to where the diagram is: empty for that folder.
    pub path: String,
    /// One node per folder this many levels down; `None` picks the level that keeps the
    /// diagram readable.
    pub depth: Option<usize>,
    /// One node per file, however many there are.
    pub files: bool,
    /// Only the files that match one of these globs, relative to `path`.
    pub include: Vec<String>,
    /// Not the files that match one of these globs.
    pub exclude: Vec<String>,
    /// The packages each module imports, as nodes.
    pub packages: bool,
    /// The tests too, left out by default: they import everything and hide the design.
    pub tests: bool,
}

impl Options {
    /// The options a marker writes as words: a path, `depth=N`, `include=<glob>`,
    /// `exclude=<glob>`, `files`, `packages` and `tests`. Fails with what is wrong.
    pub fn from_words<'a>(_words: impl IntoIterator<Item = &'a str>) -> Result<Self, String> {
        Ok(Self::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Result<Options, String> {
        Options::from_words(text.split_whitespace())
    }

    #[test]
    fn no_words_draw_the_folder_of_the_diagram() {
        assert_eq!(words(""), Ok(Options::default()));
    }

    #[test]
    fn every_option_as_words() {
        assert_eq!(
            words("src/api depth=2 include=**/*.ts include=*.js exclude=gen/** files packages tests"),
            Ok(Options {
                path: "src/api".into(),
                depth: Some(2),
                files: true,
                include: vec!["**/*.ts".into(), "*.js".into()],
                exclude: vec!["gen/**".into()],
                packages: true,
                tests: true,
            })
        );
    }

    #[test]
    fn a_wrong_word_says_what_is_wrong() {
        assert_eq!(
            words("depth=0"),
            Err("depth must be a whole number from 1: depth=0".into())
        );
        assert_eq!(
            words("depth=a"),
            Err("depth must be a whole number from 1: depth=a".into())
        );
        assert_eq!(
            words("colors=red"),
            Err("unknown option colors=red: modmap knows depth, include, exclude, files, \
                 packages and tests".into())
        );
        assert_eq!(
            words("src lib"),
            Err("two folders to draw: src and lib".into())
        );
        assert_eq!(
            words("include=["),
            Err("include=[ is no glob: unclosed character class; missing ']'".into())
        );
    }
}
