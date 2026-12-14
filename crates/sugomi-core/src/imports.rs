//! The modules a source imports: `import`, `export ... from`, `import()`, `require()` and
//! TypeScript's `import x = require()`, each with whether it only brings types.

use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, ImportDeclarationSpecifier, TSModuleReference};
use oxc_semantic::Semantic;

/// One module a source imports.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Import {
    /// As written: `./db`, `lodash/fp`.
    pub specifier: String,
    /// Gone once TypeScript compiles: `import type`, or every name imported is a type.
    pub type_only: bool,
}

/// The modules the program of `semantic` imports, in the order they appear. A specifier only known at runtime
/// (`require(name)`) is left out.
pub fn imports(semantic: &Semantic) -> Vec<Import> {
    let import = |specifier: String, type_only| Import {
        specifier,
        type_only,
    };
    semantic
        .nodes()
        .iter()
        .filter_map(|node| match node.kind() {
            AstKind::ImportDeclaration(declaration) => {
                let specifiers = declaration
                    .specifiers
                    .as_deref()
                    .map_or(&[][..], |s| s.as_slice());
                let every_name_is_a_type = !specifiers.is_empty()
                    && specifiers.iter().all(|specifier| {
                        matches!(specifier, ImportDeclarationSpecifier::ImportSpecifier(named)
                            if named.import_kind.is_type())
                    });
                Some(import(
                    declaration.source.value.display().to_string(),
                    declaration.import_kind.is_type() || every_name_is_a_type,
                ))
            }
            AstKind::ExportFromDeclaration(export) => Some(import(
                export.source.value.display().to_string(),
                export.export_kind.is_type()
                    || (!export.specifiers.is_empty()
                        && export.specifiers.iter().all(|s| s.export_kind.is_type())),
            )),
            AstKind::ExportAllDeclaration(export) => Some(import(
                export.source.value.display().to_string(),
                export.export_kind.is_type(),
            )),
            AstKind::ImportExpression(expression) => {
                Some(import(literal(&expression.source)?, false))
            }
            AstKind::CallExpression(call) => {
                let Expression::Identifier(callee) = &call.callee else {
                    return None;
                };
                if callee.name != "require" || !semantic.is_reference_to_global_variable(callee) {
                    return None;
                }
                Some(import(
                    literal(call.arguments.first()?.as_expression()?)?,
                    false,
                ))
            }
            AstKind::TSImportEqualsDeclaration(declaration) => {
                let TSModuleReference::ExternalModuleReference(reference) =
                    &declaration.module_reference
                else {
                    return None;
                };
                Some(import(
                    reference.expression.value.display().to_string(),
                    declaration.import_kind.is_type(),
                ))
            }
            _ => None,
        })
        .collect()
}

/// The text of a specifier written in the code: a string, or a template without expressions.
fn literal(expression: &Expression) -> Option<String> {
    match expression {
        Expression::StringLiteral(literal) => Some(literal.value.display().to_string()),
        Expression::TemplateLiteral(template) => template
            .single_quasi()
            .map(|quasi| quasi.display().to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn found(source: &str, path: &str) -> Vec<(String, bool)> {
        crate::parse::parse(source, Path::new(path), |_, semantic| imports(semantic))
            .unwrap()
            .into_iter()
            .map(|import| (import.specifier, import.type_only))
            .collect()
    }

    fn runtime(specifiers: &[&str]) -> Vec<(String, bool)> {
        specifiers.iter().map(|s| (s.to_string(), false)).collect()
    }

    #[test]
    fn esm_imports_and_reexports() {
        let source = "import a from './a';\nimport './b';\nimport * as c from 'c';\n\
                      export { d } from './d';\nexport * from './e';\nexport * as f from './f';\n\
                      export const g = 1;";
        assert_eq!(
            found(source, "x.mjs"),
            runtime(&["./a", "./b", "c", "./d", "./e", "./f"])
        );
    }

    #[test]
    fn requires_and_dynamic_imports_with_a_static_specifier() {
        let source = "const a = require('./a');\nrequire(`./b`);\nimport('./c');\n\
                      require(name);\nimport(`./${name}`);\nrequire('./d', 1);";
        assert_eq!(
            found(source, "x.js"),
            runtime(&["./a", "./b", "./c", "./d"])
        );
    }

    #[test]
    fn a_require_that_is_not_the_global_is_no_import() {
        let source = "function f(require) { require('./a'); }\nmodule.require('./b');";
        assert_eq!(found(source, "x.js"), runtime(&[]));
    }

    #[test]
    fn typescript_imports_of_types_only() {
        let source = "import type { A } from './a';\nimport { type B, type C } from './b';\n\
                      import { type D, e } from './d';\nimport f from './f';\n\
                      export type { G } from './g';\nexport { type H } from './h';\n\
                      export type * from './i';\nimport j = require('./j');\n\
                      import type k = require('./k');\nimport l = m.n;";
        assert_eq!(
            found(source, "x.ts"),
            [
                ("./a", true),
                ("./b", true),
                ("./d", false),
                ("./f", false),
                ("./g", true),
                ("./h", true),
                ("./i", true),
                ("./j", false),
                ("./k", true),
            ]
            .map(|(s, t)| (s.to_string(), t))
        );
    }
}
