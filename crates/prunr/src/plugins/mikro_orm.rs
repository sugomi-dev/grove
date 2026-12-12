//! MikroORM: its configuration names the entities it discovers (`entities`, `entitiesTs`:
//! folders or globs) and the folders of the migrations and seeders its CLI loads (`./migrations`
//! and `./seeders` by default), all production entries. The configuration is
//! `mikro-orm.config.*` (at the root or in `src/`), a file of the `configPaths` of the
//! `mikro-orm` key of `package.json`, or one a script passes to the CLI with `--config`.

use std::path::Path;

use serde_json::Value;

use super::{Context, Contribution, Plugin, names, normalize};

pub struct MikroOrm;

const CONVENTIONAL: &[&str] = &[
    "src/mikro-orm.config.ts",
    "src/mikro-orm.config.js",
    "mikro-orm.config.ts",
    "mikro-orm.config.js",
];

const ENTITIES: &str = "{js,cjs,mjs,ts,cts,mts}";

impl Plugin for MikroOrm {
    fn name(&self) -> &'static str {
        "@mikro-orm/core"
    }

    fn enabled(&self, context: &Context) -> bool {
        context
            .declared
            .iter()
            .any(|package| package.starts_with("@mikro-orm/"))
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let mut paths: Vec<String> = names(&context.manifest["mikro-orm"]["configPaths"])
            .into_iter()
            .map(str::to_string)
            .collect();
        paths.extend(context.configs_passed_to("mikro-orm"));
        paths.extend(CONVENTIONAL.iter().map(|path| path.to_string()));
        let mut read = Vec::new();
        for path in paths {
            let path = normalize(Path::new(&path));
            if read.contains(&path) {
                continue;
            }
            let Some(config) = contribution.read(context.root, &path) else {
                continue;
            };
            read.push(path);
            contribution.production.extend(globs(&config));
        }
    }
}

/// The globs of the files one set of options makes MikroORM load.
fn globs(options: &Value) -> Vec<String> {
    let base = options["baseDir"].as_str().unwrap_or("");
    let at = |path: &str| normalize(&Path::new(base).join(path));
    let mut found = Vec::new();
    for entities in ["entities", "entitiesTs"] {
        for path in names(&options[entities]) {
            let path = at(path);
            let pattern =
                path.contains(['*', '?', '{', '[']) || Path::new(&path).extension().is_some();
            found.push(match pattern {
                true => path,
                false => format!("{path}/**/*.{ENTITIES}"),
            });
        }
    }
    let folders = |settings: &Value, default: &str, glob: &str| -> Vec<String> {
        let glob = settings["glob"]
            .as_str()
            .unwrap_or(glob)
            .replace("!(*.d)", "*");
        let mut paths = names(&settings["pathTs"]);
        if paths.is_empty() {
            paths = names(&settings["path"]);
        }
        if paths.is_empty() {
            paths = vec![default];
        }
        paths
            .into_iter()
            .map(|path| format!("{}/{glob}", at(path)))
            .collect()
    };
    let migrations = &options["migrations"];
    if migrations["migrationsList"].is_null() {
        found.extend(folders(migrations, "migrations", "*.{js,ts,cjs}"));
    }
    found.extend(folders(&options["seeder"], "seeders", "*.{js,ts}"));
    found
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn entities_migrations_and_seeders_are_entries() {
        let dir = project(&[(
            "src/mikro-orm.config.ts",
            r#"export default defineConfig({
                entities: ["./dist/entities", "./dist/**/*.entity.js"],
                entitiesTs: ["./src/entities", "./src/user.ts", User],
                migrations: { path: "./dist/migrations", pathTs: "./src/migrations" },
                seeder: { path: "./src/seeders", glob: "!(*.d).seed.ts" },
            });"#,
        )]);
        let found = setup(dir.path(), &declared(&["@mikro-orm/core"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&[
                "dist/entities/**/*.{js,cjs,mjs,ts,cts,mts}",
                "dist/**/*.entity.js",
                "src/entities/**/*.{js,cjs,mjs,ts,cts,mts}",
                "src/user.ts",
                "src/migrations/*.{js,ts,cjs}",
                "src/seeders/*.seed.ts",
            ])
        );
        assert_eq!(found.files, strings(&["./src/mikro-orm.config.ts"]));
    }

    #[test]
    fn configs_from_package_json_and_the_cli_are_read_once_with_their_defaults() {
        let dir = project(&[
            (
                "config/orm.js",
                r#"module.exports = { baseDir: "app", migrations: { migrationsList: [] } };"#,
            ),
            ("cli.config.js", "module.exports = {};"),
        ]);
        let manifest = json!({
            "mikro-orm": { "configPaths": ["./config/orm.js", "./gone.ts"] },
            "scripts": { "a": "mikro-orm migration:up --config ./config/orm.js", "b": "mikro-orm seed --config cli.config.js" }
        });
        let found = setup(dir.path(), &declared(&["@mikro-orm/cli"]), &manifest);
        assert_eq!(
            found.production,
            strings(&[
                "app/seeders/*.{js,ts}",
                "migrations/*.{js,ts,cjs}",
                "seeders/*.{js,ts}",
            ])
        );
        assert_eq!(
            found.files,
            strings(&["./config/orm.js", "./cli.config.js"])
        );
    }
}
