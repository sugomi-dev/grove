//! The Mermaid diagram of a module graph: a node per file, or per folder when the files are too
//! many to read, with the cycles in red.

use sugomi_core::graph::Graph;

use crate::options::Options;

/// The most nodes a diagram has before its files are drawn as folders.
pub const MOST_NODES: usize = 30;

/// The Mermaid flowchart of `graph` as `options` say, with paths relative to the graph's root.
/// Fails when no module is left to draw.
pub fn diagram(_graph: &Graph, _options: &Options) -> Result<String, String> {
    Err(String::new())
}

#[cfg(test)]
mod tests {
    use sugomi_core::graph::Module;

    use super::*;

    /// A graph of `(file, imports)`, where an import that starts with `type:` brings only types
    /// and one that starts with `pkg:` is a package.
    fn graph(modules: &[(&str, &[&str])]) -> Graph {
        let mut graph = Graph::default();
        for (file, imports) in modules {
            let mut module = Module::default();
            for import in *imports {
                if let Some(package) = import.strip_prefix("pkg:") {
                    module.packages.insert(package.to_string());
                } else if let Some(target) = import.strip_prefix("type:") {
                    module.imports.insert(target.to_string(), true);
                } else {
                    module.imports.insert(import.to_string(), false);
                }
            }
            graph.modules.insert(file.to_string(), module);
        }
        graph
    }

    fn app() -> Graph {
        graph(&[
            ("index.js", &["api/users.js", "lib/db.js", "pkg:express"]),
            ("api/users.js", &["lib/db.js", "type:api/types.ts", "pkg:zod"]),
            ("api/types.ts", &[]),
            ("lib/db.js", &["lib/log.js", "pkg:pg"]),
            ("lib/log.js", &["lib/db.js"]),
            ("test/db.test.js", &["lib/db.js"]),
            ("api/users.spec.js", &["api/users.js"]),
        ])
    }

    fn draw(graph: &Graph, words: &str) -> Result<String, String> {
        diagram(graph, &Options::from_words(words.split_whitespace()).unwrap())
    }

    #[test]
    fn a_few_files_are_a_node_each_in_their_folder_without_the_tests() {
        assert_eq!(
            draw(&app(), ""),
            Ok("\
flowchart LR
  n2[\"index.js\"]
  subgraph s0[\"api\"]
    n0[\"types.ts\"]
    n1[\"users.js\"]
  end
  subgraph s1[\"lib\"]
    n3[\"db.js\"]
    n4[\"log.js\"]
  end
  n1 -.-> n0
  n1 --> n3
  n2 --> n1
  n2 --> n3
  n3 --> n4
  n4 --> n3
  classDef cycle stroke:#cf222e,stroke-width:2px
  class n3,n4 cycle
  linkStyle 4,5 stroke:#cf222e,stroke-width:2px
"
            .to_string())
        );
    }

    #[test]
    fn a_depth_draws_folders_and_a_folder_with_a_cycle_inside_is_red() {
        assert_eq!(
            draw(&app(), "depth=1"),
            Ok("\
flowchart LR
  n0[\"api/\"]
  n1[\"index.js\"]
  n2[\"lib/\"]
  n0 --> n2
  n1 --> n0
  n1 --> n2
  classDef cycle stroke:#cf222e,stroke-width:2px
  class n2 cycle
"
            .to_string())
        );
    }

    #[test]
    fn a_cycle_between_folders_is_red_but_not_through_types() {
        let graph = graph(&[
            ("a/x.js", &["b/y.js"]),
            ("b/y.js", &["a/z.js"]),
            ("a/z.js", &[]),
            ("c/w.ts", &["type:a/x.js"]),
            ("a/v.ts", &["c/w.ts"]),
        ]);
        assert_eq!(
            draw(&graph, "depth=1"),
            Ok("\
flowchart LR
  n0[\"a/\"]
  n1[\"b/\"]
  n2[\"c/\"]
  n0 --> n1
  n0 --> n2
  n1 --> n0
  n2 -.-> n0
  classDef cycle stroke:#cf222e,stroke-width:2px
  class n0,n1 cycle
  linkStyle 0,2 stroke:#cf222e,stroke-width:2px
"
            .to_string())
        );
    }

    #[test]
    fn too_many_files_are_drawn_at_the_deepest_level_that_stays_readable() {
        let mut modules: Vec<(String, Vec<&str>)> = Vec::new();
        for folder in ["src/api/users", "src/api/orders", "src/db"] {
            for n in 0..11 {
                modules.push((format!("{folder}/f{n}.js"), vec![]));
            }
        }
        modules[0].1.push("src/db/f0.js");
        let modules: Vec<(&str, &[&str])> = modules
            .iter()
            .map(|(file, imports)| (file.as_str(), imports.as_slice()))
            .collect();
        assert_eq!(
            draw(&graph(&modules), ""),
            Ok("\
flowchart LR
  n0[\"src/api/orders/\"]
  n1[\"src/api/users/\"]
  n2[\"src/db/\"]
  n1 --> n2
"
            .to_string())
        );
        let files = draw(&graph(&modules), "files").unwrap();
        assert_eq!(files.matches("[\"f").count(), 33, "{files}");
    }

    #[test]
    fn packages_and_tests_when_asked() {
        let drawn = draw(&app(), "depth=1 packages tests").unwrap();
        assert!(drawn.contains("  n3[\"test/\"]\n"), "{drawn}");
        assert!(
            drawn.contains("  p0{{\"express\"}}\n  p1{{\"pg\"}}\n  p2{{\"zod\"}}\n"),
            "{drawn}"
        );
        assert!(
            drawn.contains("  n0 --> p2\n  n1 --> p0\n  n2 --> p1\n"),
            "{drawn}"
        );
    }

    #[test]
    fn a_folder_include_and_exclude_choose_the_files() {
        let drawn = draw(&app(), "include=lib/** exclude=**/log.js").unwrap();
        assert_eq!(drawn, "flowchart LR\n  subgraph s0[\"lib\"]\n    n0[\"db.js\"]\n  end\n");
        assert_eq!(
            draw(&app(), "include=docs/**"),
            Err("no module to draw".to_string())
        );
    }

    #[test]
    fn a_module_without_imports_still_has_a_node() {
        assert_eq!(
            draw(&graph(&[("index.js", &[])]), ""),
            Ok("flowchart LR\n  n0[\"index.js\"]\n".to_string())
        );
    }
}
