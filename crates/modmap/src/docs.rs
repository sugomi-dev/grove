//! The diagrams in a Markdown file: what is between `<!-- modmap:start ... -->` and
//! `<!-- modmap:end -->`, outside code blocks.

use crate::options::Options;

/// One diagram of a Markdown file.
#[derive(Debug, PartialEq, Eq)]
pub struct Block {
    /// The line of its start marker, from 1.
    pub line: usize,
    pub options: Options,
    /// Whether what the file has is the diagram drawn now.
    pub current: bool,
}

/// `text` with each diagram drawn anew by `draw`, and the diagrams. Fails with the line of a
/// marker that is wrong, or of the diagram `draw` fails for.
pub fn redraw(
    _text: &str,
    _draw: impl FnMut(&Options) -> Result<String, String>,
) -> Result<(String, Vec<Block>), String> {
    Err(String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws a diagram that names its options' path.
    fn draw(options: &Options) -> Result<String, String> {
        match options.path.as_str() {
            "broken" => Err("no module to draw".into()),
            path => Ok(format!("flowchart LR\n  n0[\"{path}\"]\n")),
        }
    }

    #[test]
    fn each_diagram_is_drawn_between_its_markers() {
        let text = "# App\n\n<!-- modmap:start -->\n<!-- modmap:end -->\n\nText.\n\n\
                    <!-- modmap:start src depth=1 -->\nold\n<!-- modmap:end -->\n";
        let (drawn, blocks) = redraw(text, draw).unwrap();
        assert_eq!(
            drawn,
            "# App\n\n<!-- modmap:start -->\n```mermaid\nflowchart LR\n  n0[\"\"]\n```\n\
             <!-- modmap:end -->\n\nText.\n\n<!-- modmap:start src depth=1 -->\n```mermaid\n\
             flowchart LR\n  n0[\"src\"]\n```\n<!-- modmap:end -->\n"
        );
        assert_eq!(blocks.len(), 2);
        assert_eq!((blocks[0].line, blocks[0].current), (3, false));
        assert_eq!(blocks[1].options.depth, Some(1));
        assert_eq!(redraw(&drawn, draw).unwrap().0, drawn);
        assert!(redraw(&drawn, draw).unwrap().1.iter().all(|block| block.current));
    }

    #[test]
    fn markers_in_a_code_block_or_inside_a_line_are_no_diagram() {
        let text = "```md\n<!-- modmap:start -->\n<!-- modmap:end -->\n```\n\
                    Write `<!-- modmap:start -->` on a line.\n~~~\n<!-- modmap:end -->\n~~~\n";
        assert_eq!(redraw(text, draw), Ok((text.to_string(), Vec::new())));
    }

    #[test]
    fn a_wrong_marker_says_its_line() {
        let wrong = |text: &str| redraw(text, draw).unwrap_err();
        assert_eq!(
            wrong("a\n<!-- modmap:start -->\nb\n"),
            "line 2: <!-- modmap:start --> has no <!-- modmap:end --> after it"
        );
        assert_eq!(
            wrong("<!-- modmap:end -->\n"),
            "line 1: <!-- modmap:end --> has no <!-- modmap:start --> before it"
        );
        assert_eq!(
            wrong("<!-- modmap:start -->\n<!-- modmap:start -->\n"),
            "line 2: <!-- modmap:start --> inside the diagram of line 1"
        );
        assert_eq!(
            wrong("<!-- modmap:start depth=x -->\n<!-- modmap:end -->\n"),
            "line 1: depth must be a whole number from 1: depth=x"
        );
        assert_eq!(
            wrong("\n<!-- modmap:start broken -->\n<!-- modmap:end -->\n"),
            "line 2: no module to draw"
        );
    }
}
