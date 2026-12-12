//! TypeORM: the `migrations`, `entities` and `subscribers` of a connection can be globs, and
//! TypeORM loads the files they match without an `import`: they are production entries. They are
//! read from `ormconfig.*` (tool code) and from the `new DataSource({ ... })` of the files the
//! CLI gets with `-d`/`--dataSource` (tool code too) or of a `data-source.*` at the root or in
//! `src/`. A glob in a build folder (`dist/migrations/*.js`) is looked up in the sources.

use std::path::Path;

use serde_json::Value;

use super::{Context, Contribution, Plugin, names};

pub struct TypeOrm;

/// The options of a connection whose globs name files TypeORM loads.
const OPTIONS: &[&str] = &["entities", "migrations", "subscribers"];

/// The binaries of the TypeORM CLI.
const CLIS: &[&str] = &["typeorm", "typeorm-ts-node-commonjs", "typeorm-ts-node-esm"];

/// Where a data source is by convention, without the extension.
const DATA_SOURCES: &[&str] = &["data-source", "src/data-source"];

impl Plugin for TypeOrm {
    fn name(&self) -> &'static str {
        "typeorm"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let mut connections = Vec::new();
        if let Some(config) = contribution.config_file(context.root, &["ormconfig"]) {
            match config {
                Value::Array(items) => connections.extend(items),
                config => connections.push(config),
            }
        }
        let passed: Vec<String> = CLIS
            .iter()
            .flat_map(|cli| context.arguments(cli))
            .flat_map(|arguments| data_sources(&arguments))
            .collect();
        for name in &passed {
            let file = format!("./{name}");
            if context.root.join(name).is_file() && !contribution.files.contains(&file) {
                contribution.files.push(file);
            }
        }
        let conventional = DATA_SOURCES.iter().flat_map(|stem| {
            super::CONFIG_EXTENSIONS
                .iter()
                .map(move |extension| format!("{stem}.{extension}"))
        });
        let mut read = Vec::new();
        for name in passed.into_iter().chain(conventional) {
            if read.contains(&name) {
                continue;
            }
            if let Ok(source) = std::fs::read_to_string(context.root.join(&name)) {
                let options =
                    super::static_config::constructed(&source, Path::new(&name), "DataSource");
                connections.extend(options);
            }
            read.push(name);
        }
        for connection in &connections {
            for option in OPTIONS {
                for glob in names(&connection[option]) {
                    let Some(glob) = in_sources(context.root, glob) else {
                        continue;
                    };
                    if !contribution.production.contains(&glob) {
                        contribution.production.push(glob);
                    }
                }
            }
        }
    }
}

/// The files the arguments of the CLI pass with `-d`/`--dataSource`, without a leading `./`.
fn data_sources(arguments: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    for (index, argument) in arguments.iter().enumerate() {
        let value = match argument.split_once('=') {
            Some(("-d" | "--dataSource", value)) => Some(value),
            _ if ["-d", "--dataSource"].contains(&argument.as_str()) => {
                arguments.get(index + 1).map(String::as_str)
            }
            _ => None,
        };
        found.extend(value.map(|path| path.trim_start_matches("./").to_string()));
    }
    found
}

/// A glob of a connection, relative to the root, in the sources: one in a build folder
/// (`dist/migration/*.js`) without it, also inside `src/`, wherever its folder exists, and with
/// either extension. `None` for a negated glob or one whose folder is in no source.
fn in_sources(root: &Path, glob: &str) -> Option<String> {
    let glob = super::normalize(Path::new(glob));
    if glob.starts_with('!') {
        return None;
    }
    let Some((first, rest)) = glob.split_once('/') else {
        return Some(glob);
    };
    if !crate::project::BUILD_FOLDERS.contains(&first) {
        return Some(glob);
    }
    let rest = match rest.strip_suffix(".js") {
        Some(stem) => format!("{stem}.{{js,ts}}"),
        None => rest.to_string(),
    };
    [rest.clone(), format!("src/{rest}")]
        .into_iter()
        .find(|candidate| {
            let fixed: Vec<&str> = candidate
                .split('/')
                .take_while(|segment| !segment.contains(['*', '?', '{', '[']))
                .collect();
            root.join(fixed.join("/")).is_dir()
        })
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_globs_of_ormconfig_are_entries_and_build_folders_point_to_the_sources() {
        let dir = project(&[
            (
                "ormconfig.json",
                r#"[
                    { "entities": ["./src/entity/**/*.ts", "!x"], "migrations": "dist/migration/*.js" },
                    { "subscribers": ["dist/src/subscriber/*.js", "out/**/*.subscriber.ts"], "entities": ["build/gone/*.js", "src/entity/**/*.ts", "*.entity.ts"] }
                ]"#,
            ),
            ("src/migration/1-init.ts", ""),
            ("src/subscriber/a.ts", ""),
        ]);
        let found = setup(dir.path(), &declared(&["typeorm"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&[
                "src/entity/**/*.ts",
                "src/migration/*.{js,ts}",
                "*.entity.ts",
                "src/subscriber/*.{js,ts}",
                "**/*.subscriber.ts",
            ])
        );
        assert_eq!(found.files, strings(&["./ormconfig.json"]));
        let dir = project(&[(
            "ormconfig.js",
            "module.exports = { entities: ['lib/x/*.js'] };",
        )]);
        let found = setup(dir.path(), &declared(&["typeorm"]), &json!({}));
        assert!(found.production.is_empty());
    }

    #[test]
    fn the_data_source_the_cli_gets_and_the_conventional_ones_are_read() {
        let dir = project(&[
            (
                "src/db/source.ts",
                r#"import { DataSource } from "typeorm";
                   export const source = new DataSource({ migrations: [__dirname + "/migrations/*.ts"] });"#,
            ),
            (
                "src/data-source.ts",
                r#"export default new DataSource({ entities: [User, "src/entities/*.ts"] });"#,
            ),
        ]);
        let manifest = json!({ "scripts": {
            "migrate": "typeorm-ts-node-commonjs migration:run -d src/db/source.ts",
            "revert": "typeorm migration:revert --dataSource=src/db/source.ts",
            "gone": "typeorm-ts-node-esm schema:log -d src/gone.ts",
            "show": "typeorm migration:show -d"
        } });
        let found = setup(dir.path(), &declared(&["typeorm"]), &manifest);
        assert_eq!(
            found.production,
            strings(&["src/db/migrations/*.ts", "src/entities/*.ts"])
        );
        assert_eq!(found.files, strings(&["./src/db/source.ts"]));
    }
}
