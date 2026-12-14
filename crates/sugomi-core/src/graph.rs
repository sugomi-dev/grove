//! The module graph of a project: each source, and the sources and packages it imports.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// What one source imports.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Module {
    /// The sources it imports, and whether only for types: an import of the same source that
    /// also brings values makes it `false`.
    pub imports: BTreeMap<String, bool>,
    /// The packages it imports, by name.
    pub packages: BTreeSet<String>,
    /// The specifiers of the files it imports that do not exist, as written.
    pub unresolved: Vec<String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Graph {
    /// Every source under the root, by its path relative to it with `/` separators.
    pub modules: BTreeMap<String, Module>,
    /// The sources that do not parse, with the parser's error: they import nothing.
    pub broken: Vec<(String, String)>,
}

impl Graph {
    /// The graph of the sources under `root`: every JavaScript and TypeScript file but the
    /// declaration files, `node_modules` and what the ignore files leave out. An import of a
    /// file that is no source under `root` (JSON, a file above it) and of a builtin is left out.
    pub fn load(_root: &Path) -> Self {
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (path, source) in files {
            let path = dir.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, source).unwrap();
        }
        dir
    }

    #[test]
    fn each_source_with_the_sources_and_packages_it_imports() {
        let dir = project(&[
            (
                "src/index.js",
                "const db = require('./db');\nconst fs = require('node:fs');\n\
                 require('express/lib/router');\nrequire('./config.json');\nrequire('./missing');",
            ),
            ("src/db.ts", "import type { Row } from './types';\nimport pg from 'pg';"),
            ("src/types.ts", "export type Row = {};"),
            ("src/env.d.ts", "declare const a: number;"),
            ("src/config.json", "{}"),
            ("node_modules/pg/index.js", "module.exports = {};"),
        ]);
        let graph = Graph::load(dir.path());
        let names: Vec<&str> = graph.modules.keys().map(String::as_str).collect();
        assert_eq!(names, ["src/db.ts", "src/index.js", "src/types.ts"]);
        let index = &graph.modules["src/index.js"];
        assert_eq!(index.imports, BTreeMap::from([("src/db.ts".to_string(), false)]));
        assert_eq!(index.packages, BTreeSet::from(["express".to_string()]));
        assert_eq!(index.unresolved, ["./missing"]);
        let db = &graph.modules["src/db.ts"];
        assert_eq!(db.imports, BTreeMap::from([("src/types.ts".to_string(), true)]));
        assert_eq!(db.packages, BTreeSet::from(["pg".to_string()]));
        assert!(graph.broken.is_empty());
    }

    #[test]
    fn a_source_imported_for_types_and_values_is_a_value_import() {
        let dir = project(&[
            ("a.ts", "import type { B } from './b';\nimport { b } from './b';"),
            ("b.ts", "export type B = 1; export const b = 1;"),
        ]);
        let graph = Graph::load(dir.path());
        assert_eq!(
            graph.modules["a.ts"].imports,
            BTreeMap::from([("b.ts".to_string(), false)])
        );
    }

    #[test]
    fn a_source_that_does_not_parse_is_broken_and_imports_nothing() {
        let dir = project(&[("a.js", "require('./b');"), ("b.js", "const = 1;")]);
        let graph = Graph::load(dir.path());
        assert_eq!(graph.modules["b.js"], Module::default());
        assert_eq!(graph.broken.len(), 1);
        assert_eq!(graph.broken[0].0, "b.js");
        assert!(!graph.broken[0].1.is_empty());
    }
}
