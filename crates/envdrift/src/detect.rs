//! The environment variables a source reads: `process.env.X`, `process.env["X"]`,
//! `const { X } = process.env` and `import.meta.env.X`, through any alias of `process` or of its
//! `env`. A name only known at runtime (`process.env[name]`) is a use too, that cannot be
//! resolved.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, BinaryOperator, BindingPattern, Expression, IdentifierReference, ImportDeclaration,
    ImportDeclarationSpecifier, UnaryOperator, VariableDeclarator,
};
use oxc_semantic::{NodeId, Semantic, SymbolId};
use oxc_span::{GetSpan, Span};

/// Where a variable is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    /// `process.env`: Node.js, Bun, and the bundlers that replace it.
    Process,
    /// `import.meta.env`: Vite and the frameworks built on it.
    ImportMeta,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Name {
    /// A name written in the code.
    Static(String),
    /// A name only known at runtime, with the source text that reads it.
    Dynamic(String),
}

/// One read of a variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    pub name: Name,
    pub origin: Origin,
    /// From 1.
    pub line: u32,
    /// From 1, in characters.
    pub column: u32,
}

/// What a source says about the environment.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Scan {
    /// The variables it reads, in the order they appear.
    pub uses: Vec<Use>,
    /// The names in capitals it writes as an object key or a string: a schema that validates
    /// `process.env` as a whole (`z.object({ PORT: ... }).parse(process.env)`) names the
    /// variables it reads that way.
    pub named: BTreeSet<String>,
}

/// What `source` says about the environment, parsed as its path's extension says. Fails with
/// the parser's first diagnostic.
pub fn scan(source: &str, path: &Path) -> Result<Scan, String> {
    sugomi_core::parse::parse(source, path, |_, semantic| {
        let mut detector = Detector {
            semantic,
            source,
            process: BTreeSet::new(),
            env: BTreeMap::new(),
            scan: Scan::default(),
        };
        detector.aliases();
        detector.reads();
        detector.scan
    })
}

/// A name written the way environment variables are: capitals, digits and `_`, from two
/// characters on.
fn is_constant_case(name: &str) -> bool {
    name.len() > 1
        && name.starts_with(|c: char| c.is_ascii_uppercase())
        && name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// The modules `process` can be imported or required from.
const PROCESS_MODULES: &[&str] = &["process", "node:process"];

struct Detector<'s, 'a> {
    semantic: &'s Semantic<'a>,
    source: &'s str,
    /// Bindings that hold `process`.
    process: BTreeSet<SymbolId>,
    /// Bindings that hold an `env` object, and which one.
    env: BTreeMap<SymbolId, Origin>,
    scan: Scan,
}

impl<'a> Detector<'_, 'a> {
    /// Finds every binding of `process` and of its `env`, until no declaration adds one: an alias
    /// can come from another (`const copy = env`).
    fn aliases(&mut self) {
        loop {
            let before = (self.process.len(), self.env.len());
            for node in self.semantic.nodes().iter() {
                match node.kind() {
                    AstKind::ImportDeclaration(import) => self.import(import),
                    AstKind::VariableDeclarator(declarator) => self.alias(declarator),
                    _ => {}
                }
            }
            if before == (self.process.len(), self.env.len()) {
                break;
            }
        }
    }

    /// `import process from "node:process"`, `import * as p`, `import { env }`.
    fn import(&mut self, import: &ImportDeclaration) {
        if !is_process_module(&import.source.value.display().to_string()) {
            return;
        }
        for specifier in import.specifiers.iter().flatten() {
            match specifier {
                ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                    self.process.insert(default.local.symbol_id());
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => {
                    self.process.insert(namespace.local.symbol_id());
                }
                ImportDeclarationSpecifier::ImportSpecifier(named) => {
                    if named.imported.name() == "env" {
                        self.env.insert(named.local.symbol_id(), Origin::Process);
                    }
                }
            }
        }
    }

    /// `const p = process`, `const { env } = process`, `const env = process.env` and
    /// `const { A, ...rest } = process.env`, where `rest` is an `env` too.
    fn alias(&mut self, declarator: &VariableDeclarator<'a>) {
        let Some(init) = &declarator.init else {
            return;
        };
        if self.is_process(init) {
            match &declarator.id {
                BindingPattern::BindingIdentifier(ident) => {
                    self.process.insert(ident.symbol_id());
                }
                BindingPattern::ObjectPattern(object) => {
                    for property in &object.properties {
                        if property.key.static_name().is_some_and(|name| name == "env")
                            && let BindingPattern::BindingIdentifier(ident) = &property.value
                        {
                            self.env.insert(ident.symbol_id(), Origin::Process);
                        }
                    }
                }
                _ => {}
            }
        } else if let Some(origin) = self.env_of(init) {
            let alias = match &declarator.id {
                BindingPattern::ObjectPattern(object) => object
                    .rest
                    .as_deref()
                    .and_then(|rest| rest.argument.get_binding_identifier()),
                id => id.get_binding_identifier(),
            };
            if let Some(ident) = alias {
                self.env.insert(ident.symbol_id(), origin);
            }
        }
    }

    /// Every read of a variable, in the order of the source.
    fn reads(&mut self) {
        for node in self.semantic.nodes().iter() {
            match node.kind() {
                AstKind::StaticMemberExpression(member) => {
                    if let Some(origin) = self.env_of(&member.object)
                        && self.reads_member(node.id(), member.span)
                    {
                        let name = Name::Static(member.property.name.to_string());
                        self.found(name, origin, member.span);
                    }
                }
                AstKind::ComputedMemberExpression(member) => {
                    if let Some(origin) = self.env_of(&member.object)
                        && self.reads_member(node.id(), member.span)
                    {
                        let name = match member.static_property_name() {
                            Some(name) => Name::Static(name.display().to_string()),
                            None => Name::Dynamic(self.text(member.span)),
                        };
                        self.found(name, origin, member.span);
                    }
                }
                AstKind::VariableDeclarator(declarator) => {
                    if let Some(init) = &declarator.init
                        && let Some(origin) = self.env_of(init)
                        && let BindingPattern::ObjectPattern(object) = &declarator.id
                    {
                        for property in &object.properties {
                            let name = match property.key.static_name() {
                                Some(name) => Name::Static(name.display().to_string()),
                                None => Name::Dynamic(self.text(property.span)),
                            };
                            self.found(name, origin, property.span);
                        }
                    }
                }
                AstKind::ObjectProperty(property) => {
                    if let Some(name) = property.key.static_name() {
                        self.named(&name.display().to_string());
                    }
                }
                AstKind::StringLiteral(literal) => {
                    self.named(&literal.value.display().to_string());
                }
                AstKind::BinaryExpression(binary) if binary.operator == BinaryOperator::In => {
                    if let Expression::StringLiteral(name) = &binary.left
                        && let Some(origin) = self.env_of(&binary.right)
                    {
                        let name = Name::Static(name.value.display().to_string());
                        self.found(name, origin, binary.left.span());
                    }
                }
                _ => {}
            }
        }
    }

    /// Whether the member at `node` reads a variable: not when the code sets it, deletes it, or
    /// calls it (`process.env.hasOwnProperty("X")` calls a method of the object).
    fn reads_member(&self, node: NodeId, span: Span) -> bool {
        match self.semantic.nodes().parent_kind(node) {
            AstKind::AssignmentExpression(assignment) => assignment.left.span() != span,
            AstKind::UpdateExpression(_) => false,
            AstKind::UnaryExpression(unary) => unary.operator != UnaryOperator::Delete,
            AstKind::CallExpression(call) => call.callee.span() != span,
            _ => true,
        }
    }

    /// Which `env` object `expression` is, if it is one.
    fn env_of(&self, expression: &Expression) -> Option<Origin> {
        match expression.get_inner_expression() {
            Expression::StaticMemberExpression(member) if member.property.name == "env" => {
                if self.is_process(&member.object) {
                    Some(Origin::Process)
                } else if is_import_meta(&member.object) {
                    Some(Origin::ImportMeta)
                } else {
                    None
                }
            }
            Expression::ComputedMemberExpression(member)
                if member
                    .static_property_name()
                    .is_some_and(|name| name == "env")
                    && self.is_process(&member.object) =>
            {
                Some(Origin::Process)
            }
            Expression::Identifier(ident) => self
                .symbol(ident)
                .and_then(|symbol| self.env.get(&symbol).copied()),
            _ => None,
        }
    }

    /// Whether `expression` is `process`: the global (also as `globalThis.process`), a binding of
    /// it, or `require("process")`.
    fn is_process(&self, expression: &Expression) -> bool {
        match expression.get_inner_expression() {
            Expression::Identifier(ident) => {
                (ident.name == "process" && self.semantic.is_reference_to_global_variable(ident))
                    || self
                        .symbol(ident)
                        .is_some_and(|symbol| self.process.contains(&symbol))
            }
            Expression::StaticMemberExpression(member) => {
                member.property.name == "process"
                    && matches!(member.object.get_inner_expression(), Expression::Identifier(global)
                        if global.name == "globalThis"
                            && self.semantic.is_reference_to_global_variable(global))
            }
            Expression::CallExpression(call) => {
                matches!(&call.callee, Expression::Identifier(require)
                    if require.name == "require"
                        && self.semantic.is_reference_to_global_variable(require))
                    && matches!(call.arguments.as_slice(), [Argument::StringLiteral(module)]
                        if is_process_module(&module.value.display().to_string()))
            }
            _ => false,
        }
    }

    fn symbol(&self, ident: &IdentifierReference) -> Option<SymbolId> {
        self.semantic
            .scoping()
            .get_reference(ident.reference_id())
            .symbol_id()
    }

    fn text(&self, span: Span) -> String {
        span.source_text(self.source).to_string()
    }

    fn named(&mut self, name: &str) {
        if is_constant_case(name) {
            self.scan.named.insert(name.to_string());
        }
    }

    fn found(&mut self, name: Name, origin: Origin, span: Span) {
        let before = &self.source[..span.start as usize];
        let line_start = before.rfind('\n').map_or(0, |newline| newline + 1);
        self.scan.uses.push(Use {
            name,
            origin,
            line: before.matches('\n').count() as u32 + 1,
            column: before[line_start..].chars().count() as u32 + 1,
        });
    }
}

/// `import.meta`.
fn is_import_meta(expression: &Expression) -> bool {
    matches!(expression.get_inner_expression(), Expression::ImportMeta(_))
}

fn is_process_module(specifier: &str) -> bool {
    PROCESS_MODULES.contains(&specifier)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each use as `NAME@line:column`, `?source@line:column` when it cannot be resolved, and with
    /// a `meta:` prefix when it is read from `import.meta.env`.
    fn found_in(path: &str, source: &str) -> Vec<String> {
        scan(source, Path::new(path))
            .unwrap()
            .uses
            .into_iter()
            .map(|found| {
                let origin = match found.origin {
                    Origin::Process => "",
                    Origin::ImportMeta => "meta:",
                };
                let name = match found.name {
                    Name::Static(name) => name,
                    Name::Dynamic(source) => format!("?{source}"),
                };
                format!("{origin}{name}@{}:{}", found.line, found.column)
            })
            .collect()
    }

    fn found(source: &str) -> Vec<String> {
        found_in("index.js", source)
    }

    #[test]
    fn a_member_of_process_env_is_a_use_where_its_expression_starts() {
        assert_eq!(
            found("const url = process.env.DATABASE_URL;\n  if (process.env.DEBUG) {}"),
            ["DATABASE_URL@1:13", "DEBUG@2:7"]
        );
    }

    #[test]
    fn a_name_in_brackets_is_a_use_when_it_is_a_literal() {
        assert_eq!(
            found("process.env['API_KEY']; process.env[`TOKEN`]; process.env.FOO?.trim();"),
            ["API_KEY@1:1", "TOKEN@1:25", "FOO@1:47"]
        );
    }

    #[test]
    fn destructuring_process_env_uses_each_name_it_takes() {
        assert_eq!(
            found("const { A, B: b, C = '1', ...rest } = process.env;\nrest.D;"),
            ["A@1:9", "B@1:12", "C@1:18", "D@2:1"]
        );
    }

    #[test]
    fn an_alias_of_process_env_or_of_process_is_followed() {
        let source = "const env = process.env;\nenv.X;\nconst { Y } = env;\n\
                      const { env: e } = process;\ne.Z;\nconst copy = env;\ncopy.W;";
        assert_eq!(found(source), ["X@2:1", "Y@3:9", "Z@5:1", "W@7:1"]);
    }

    #[test]
    fn process_imported_or_required_from_its_module_is_process() {
        let esm = "import process from 'node:process';\nimport * as p from 'process';\n\
                   import { env } from 'node:process';\nprocess.env.A; p.env.B; env.C;";
        assert_eq!(found_in("index.mjs", esm), ["A@4:1", "B@4:16", "C@4:25"]);
        let cjs = "const p = require('node:process');\nconst { env } = require('process');\n\
                   p.env.D; env.E; require('other').env.F;";
        assert_eq!(found(cjs), ["D@3:1", "E@3:10"]);
    }

    #[test]
    fn import_meta_env_is_read_like_process_env() {
        let source = "const url: string = import.meta.env.VITE_API_URL;\n\
                      const { MODE } = import.meta.env;";
        assert_eq!(
            found_in("main.ts", source),
            ["meta:VITE_API_URL@1:21", "meta:MODE@2:9"]
        );
    }

    #[test]
    fn a_name_only_known_at_runtime_cannot_be_resolved() {
        let source = "process.env[name];\nconst { [key]: value } = process.env;\n\
                      process.env['A_' + suffix];";
        assert_eq!(
            found(source),
            [
                "?process.env[name]@1:1",
                "?[key]: value@2:9",
                "?process.env['A_' + suffix]@3:1"
            ]
        );
    }

    #[test]
    fn writes_calls_and_the_whole_object_are_not_uses() {
        let source = "process.env.SET = '1';\ndelete process.env.GONE;\n\
                      process.env.DEFAULT ??= 'x';\nprocess.env.COUNT++;\n\
                      process.env.hasOwnProperty('X');\nspawn('ls', { env: process.env });\n\
                      const all = { ...process.env };\nObject.keys(process.env);";
        assert_eq!(found(source), Vec::<String>::new());
    }

    #[test]
    fn a_local_named_process_is_not_the_global() {
        let source = "function run(process) { return process.env.LOCAL; }\n\
                      { const process = {}; process.env.ALSO_LOCAL; }";
        assert_eq!(found(source), Vec::<String>::new());
    }

    #[test]
    fn a_test_with_in_wrappers_and_global_this_still_read_the_name() {
        let source = "if ('FLAG' in process.env) {}\n(process.env as any).CAST;\n\
                      (process.env).PAREN;\nglobalThis.process.env.GLOBAL;";
        assert_eq!(
            found_in("index.ts", source),
            ["FLAG@1:5", "CAST@2:1", "PAREN@3:1", "GLOBAL@4:1"]
        );
    }

    #[test]
    fn other_members_of_process_and_other_objects_are_not_env() {
        let source = "import { env } from 'node:process';\nimport { argv } from 'process';\n\
                      import { env as other } from './config.js';\nlet unset;\n\
                      const { argv: args } = process;\nconst [first] = process;\n\
                      const [second] = process.env;\nother['X'];\n'A' in other;\n\
                      process['env'].BRACKETED; env.FROM_IMPORT;";
        assert_eq!(
            found_in("index.mjs", source),
            ["BRACKETED@10:1", "FROM_IMPORT@10:27"]
        );
    }

    #[test]
    fn names_in_capitals_the_code_writes_as_keys_or_strings_are_collected() {
        let source = "const schema = z.object({ PUBLIC_URL: z.url(), 'API_KEY': z.string(), \
                      port: z.number(), [KEY]: 1, A: 1 });\n\
                      const list = ['REGION', 'lower', 'Mixed_Case', `TEMPLATE`];\n\
                      export const env = schema.parse(process.env);";
        let named = scan(source, Path::new("env.mjs")).unwrap().named;
        assert_eq!(
            named.into_iter().collect::<Vec<_>>(),
            ["API_KEY", "PUBLIC_URL", "REGION"]
        );
    }

    #[test]
    fn columns_count_characters_not_bytes() {
        assert_eq!(found("const ação = process.env.X;"), ["X@1:14"]);
    }

    #[test]
    fn a_source_that_does_not_parse_is_an_error() {
        assert!(scan("const = ;", Path::new("index.js")).is_err());
    }
}
