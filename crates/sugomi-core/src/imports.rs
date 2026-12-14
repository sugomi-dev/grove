//! The modules a source imports: `import`, `export ... from`, `import()`, `require()` and
//! TypeScript's `import x = require()`, each with whether it only brings types.

use oxc_ast::ast::Program;
use oxc_semantic::Semantic;

/// One module a source imports.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Import {
    /// As written: `./db`, `lodash/fp`.
    pub specifier: String,
    /// Gone once TypeScript compiles: `import type`, or every name imported is a type.
    pub type_only: bool,
}

/// The modules `program` imports, in the order they appear. A specifier only known at runtime
/// (`require(name)`) is left out.
pub fn imports(_program: &Program, _semantic: &Semantic) -> Vec<Import> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn found(source: &str, path: &str) -> Vec<(String, bool)> {
        crate::parse::parse(source, Path::new(path), |program, semantic| {
            imports(program, semantic)
        })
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
        assert_eq!(found(source, "x.js"), runtime(&["./a", "./b", "./c", "./d"]));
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
