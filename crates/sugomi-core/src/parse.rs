//! One source parsed with oxc, the way Node.js and the bundlers read it.

use std::path::Path;

use oxc_allocator::Allocator;
use oxc_ast::ast::Program;
use oxc_parser::{ParseOptions, Parser};
use oxc_semantic::{Semantic, SemanticBuilder};
use oxc_span::SourceType;

/// Parses `source` as its path's extension says, and gives `read` the program with its semantic
/// model: scopes, symbols, references and the parent of each node. The tree lives only as long as
/// `read` runs. Fails with the parser's first diagnostic.
///
/// A file whose extension says nothing of its module system (`.js`, or one a tool compiles) is
/// read as CommonJS, so it can `return` at its top level. JSX is allowed outside TypeScript, as
/// many `.js` files have it (Create React App, webpack examples).
pub fn parse<T>(
    source: &str,
    path: &Path,
    read: impl for<'a> FnOnce(&Program<'a>, &Semantic<'a>) -> T,
) -> Result<T, String> {
    let allocator = Allocator::default();
    let source_type = SourceType::from_path(path).unwrap_or(SourceType::cjs());
    let source_type = match source_type.is_typescript() {
        true => source_type,
        false => source_type.with_jsx(true),
    };
    let options = ParseOptions {
        allow_return_outside_function: true,
        ..ParseOptions::default()
    };
    let parsed = Parser::new(&allocator, source, source_type)
        .with_options(options)
        .parse();
    if let Some(error) = parsed.diagnostics.first() {
        return Err(error.to_string());
    }
    let program = allocator.alloc(parsed.program);
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    Ok(read(program, &semantic))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn statements(source: &str, path: &str) -> Result<usize, String> {
        parse(source, Path::new(path), |program, _| program.body.len())
    }

    #[test]
    fn a_commonjs_module_can_return_at_its_top_level() {
        assert_eq!(
            statements("if (x) return;\nmodule.exports = 1;", "a.js"),
            Ok(2)
        );
    }

    #[test]
    fn javascript_can_have_jsx_and_typescript_types() {
        assert_eq!(statements("const a = <div />;", "a.js"), Ok(1));
        assert_eq!(statements("const a: number = 1;", "a.ts"), Ok(1));
        assert_eq!(statements("const a = <A>b;", "a.ts"), Ok(1));
    }

    #[test]
    fn an_extension_that_is_no_script_is_read_as_commonjs() {
        assert_eq!(statements("return;", "a.vue"), Ok(1));
    }

    #[test]
    fn a_syntax_error_is_the_parsers_first_diagnostic() {
        let error = statements("const = 1;", "a.js").unwrap_err();
        assert!(!error.is_empty());
    }

    #[test]
    fn the_semantic_model_knows_the_symbols() {
        let symbols = parse(
            "const a = 1; function b() {}",
            Path::new("a.js"),
            |_, semantic| semantic.scoping().symbols_len(),
        );
        assert_eq!(symbols, Ok(2));
    }
}
