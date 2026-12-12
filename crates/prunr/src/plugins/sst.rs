//! SST: the functions its `sst.config.ts` deploys name their handler as `file.export`
//! (`handler: "src/api.handler"`, `api.route("GET /", "src/api.handler")`,
//! `queue.subscribe("src/queue.handler")`), and each file is a production entry the platform
//! calls. The handlers are also read in the files the configuration imports (its `infra/`
//! folder). The configuration defines the infrastructure: it is a production entry too.
//! `sst shell`, `sst bind`, `sst dev` and `sst env` run the command after them.

use std::path::Path;

use oxc_allocator::Allocator;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, Expression};
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;

use super::{Context, Contribution, Plugin, normalize, source_file};

pub struct Sst;

const CONFIG: &str = "sst.config.ts";

impl Plugin for Sst {
    fn name(&self) -> &'static str {
        "sst"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let commands = context.wrapped(
            "sst",
            &["bind", "dev", "env", "shell"],
            &["print-logs", "script"],
        );
        contribution
            .scripts
            .extend(commands.into_iter().map(|words| words.join(" ")));
        let Ok(source) = std::fs::read_to_string(context.root.join(CONFIG)) else {
            return;
        };
        contribution.production.push(CONFIG.into());
        let (mut handlers, imports) = read(&source);
        for import in imports {
            let Some(file) = source_file(context.root, &import) else {
                continue;
            };
            let source = std::fs::read_to_string(context.root.join(&file)).unwrap_or_default();
            handlers.extend(read(&source).0);
        }
        for handler in handlers {
            // `src/api.handler`: the file, then the function it exports.
            let Some((file, _)) = handler.rsplit_once('.') else {
                continue;
            };
            contribution
                .production
                .extend(source_file(context.root, file));
        }
    }
}

/// The handlers a file names and the relative modules it imports.
fn read(source: &str) -> (Vec<String>, Vec<String>) {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program)
        .semantic;
    let mut handlers = Vec::new();
    let mut imports = Vec::new();
    for node in semantic.nodes().iter() {
        match node.kind() {
            AstKind::ObjectProperty(property)
                if property
                    .key
                    .static_name()
                    .is_some_and(|key| key == "handler") =>
            {
                handlers.extend(string(&property.value));
            }
            AstKind::CallExpression(call) => {
                let Expression::StaticMemberExpression(member) = &call.callee else {
                    continue;
                };
                let arguments = &call.arguments;
                match member.property.name.as_str() {
                    "route" => handlers.extend(arguments.get(1).and_then(argument)),
                    "subscribe" => handlers.extend(subscriber(arguments)),
                    _ => {}
                }
            }
            AstKind::ImportExpression(import) => imports.extend(string(&import.source)),
            AstKind::ImportDeclaration(import) => {
                imports.push(import.source.value.display().to_string());
            }
            _ => {}
        }
    }
    let imports = imports
        .into_iter()
        .filter(|specifier| specifier.starts_with('.'))
        .map(|specifier| normalize(Path::new(&specifier)))
        .collect();
    (handlers, imports)
}

/// The handler a `subscribe` call names: its second argument, or its first when the second is
/// none or options without a `handler` (`bus.subscribe("event", "src/a.handler")`,
/// `queue.subscribe("src/a.handler")`).
fn subscriber(arguments: &[Argument]) -> Option<String> {
    let second = arguments.get(1).and_then(Argument::as_expression);
    let subscriber = match second {
        Some(Expression::ObjectExpression(options))
            if !options.properties.iter().any(|property| {
                property
                    .as_property()
                    .and_then(|property| property.key.static_name())
                    .is_some_and(|key| key == "handler")
            }) =>
        {
            arguments.first()
        }
        None => arguments.first(),
        Some(_) => arguments.get(1),
    };
    subscriber
        .and_then(argument)
        .filter(|handler| handler.contains('.'))
}

fn argument(argument: &Argument) -> Option<String> {
    string(argument.as_expression()?)
}

fn string(expression: &Expression) -> Option<String> {
    match expression {
        Expression::StringLiteral(literal) => Some(literal.value.display().to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn handlers_in_the_config_and_what_it_imports_are_entries() {
        let dir = project(&[
            (
                "sst.config.ts",
                r#"import { other } from "./infra/other";
                import { aws } from "@pulumi/aws";
                export default $config({
                  async run() {
                    await import("./infra/api");
                    await import("./infra/gone");
                    await import(name);
                    new sst.aws.Function("A", { handler: "src/a.handler", [key]: 1, handler: other });
                    new sst.aws.Function("B", { handler: "nodot" });
                  },
                });"#,
            ),
            (
                "infra/api.ts",
                r#"api.route("GET /", "src/route.handler");
                api.route("GET /x", { handler: "src/inline.handler" });
                bus.subscribe("event.name", "src/second.handler");
                bus.subscribe("event.other", { handler: "src/options.handler" });
                queue.subscribe("src/first.handler");
                queue.subscribe("src/batch.handler", { batch: 1 });
                queue.subscribe(handler);
                queue.subscribe("nodot");
                topic["subscribe"]("src/computed.handler");
                console.log("src/log.handler");"#,
            ),
            ("infra/other.ts", "export const other = 1;"),
            ("src/a.ts", ""),
            ("src/route.ts", ""),
            ("src/inline.ts", ""),
            ("src/second.ts", ""),
            ("src/options.ts", ""),
            ("src/first.ts", ""),
            ("src/batch.ts", ""),
        ]);
        let manifest = json!({
            "scripts": {
                "a": "sst shell --stage dev -- node scripts/a.js",
                "b": "sst bind \"vitest run\"",
                "c": "sst deploy --print-logs",
                "d": "sst dev --print-logs next dev"
            }
        });
        let found = setup(dir.path(), &declared(&["sst"]), &manifest);
        assert_eq!(
            found.scripts,
            strings(&["node scripts/a.js", "vitest run", "next dev"])
        );
        assert_eq!(
            found.production,
            strings(&[
                "sst.config.ts",
                "src/a.ts",
                "src/route.ts",
                "src/inline.ts",
                "src/second.ts",
                "src/options.ts",
                "src/first.ts",
                "src/batch.ts",
            ])
        );
    }

    #[test]
    fn without_a_config_only_the_scripts_count() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["sst"]), &json!({}));
        assert_eq!(found, Default::default());
    }
}
