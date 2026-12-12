//! Buf: the plugins `buf.gen.yaml` runs are commands, a `local` (or v1 `path`) binary or
//! `protoc-gen-<name>` for a v1 `plugin`/`name`, like `protoc-gen-es` from
//! `@bufbuild/protoc-gen-es`. A `remote` plugin runs on the Buf registry.

use super::{Context, Contribution, Plugin};

pub struct Buf;

impl Plugin for Buf {
    fn name(&self) -> &'static str {
        "@bufbuild/buf"
    }

    fn enabled(&self, context: &Context) -> bool {
        ["@bufbuild/buf", "@bufbuild/protoc-gen-es"]
            .iter()
            .any(|name| context.declared.contains(*name))
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let Ok(source) = std::fs::read_to_string(context.root.join("buf.gen.yaml")) else {
            return;
        };
        contribution.packages.insert(self.name().to_string());
        contribution.scripts.extend(commands(&source));
    }
}

/// The commands of the plugins of a `buf.gen.yaml`.
fn commands(source: &str) -> Vec<String> {
    source
        .lines()
        .map(|line| line.split(" #").next().unwrap_or_default().trim())
        .filter_map(|line| line.trim_start_matches("- ").split_once(':'))
        .filter_map(|(key, value)| {
            let value = value.trim();
            let words = value.strip_prefix('[').and_then(|v| v.strip_suffix(']'));
            let value = match words {
                Some(words) => words.split(',').map(unquote).collect::<Vec<_>>().join(" "),
                None => unquote(value),
            };
            match key.trim() {
                _ if value.is_empty() => None,
                "local" | "path" => Some(value),
                "plugin" | "name" if !value.contains('/') => Some(format!("protoc-gen-{value}")),
                _ => None,
            }
        })
        .collect()
}

fn unquote(text: &str) -> String {
    text.trim().trim_matches(['"', '\'']).to_string()
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::commands;
    use serde_json::json;

    #[test]
    fn local_binaries_and_v1_plugin_names_are_commands() {
        let source = "version: v2\nplugins:\n  # generated code\n  - local: protoc-gen-es # es\n    \
                      out: gen\n  - local: [\"node\", 'plugin.js']\n  - remote: buf.build/x/y\n  \
                      - plugin: buf.build/x/z\n  - name: \"go\"\n    path: bin/protoc-gen-go\n  \
                      - local:\n";
        assert_eq!(
            commands(source),
            [
                "protoc-gen-es",
                "node plugin.js",
                "protoc-gen-go",
                "bin/protoc-gen-go"
            ]
        );
    }

    #[test]
    fn its_generator_enables_it_and_a_config_makes_buf_used() {
        let dir = project(&[("buf.gen.yaml", "plugins:\n  - local: protoc-gen-es\n")]);
        let found = setup(
            dir.path(),
            &declared(&["@bufbuild/protoc-gen-es"]),
            &json!({}),
        );
        assert_eq!(found.scripts, strings(&["protoc-gen-es"]));
        assert!(found.packages.contains("@bufbuild/buf"));
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["@bufbuild/buf"]), &json!({}));
        assert!(found.packages.is_empty());
    }
}
