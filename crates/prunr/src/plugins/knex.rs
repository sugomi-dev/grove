//! Knex: its CLI reads `knexfile.*` (tool code) and runs every file in the migrations and seeds
//! directories it names (`./migrations` and `./seeds` by default), which no file imports: they
//! are production entries, since they run against the production database. The `client` of each
//! environment is the driver Knex requires by name.

use serde_json::Value;

use super::{Context, Contribution, Plugin, folder, names};

pub struct Knex;

/// The driver package of each `client` Knex knows by another name.
const DRIVERS: &[(&str, &str)] = &[
    ("pg", "pg"),
    ("postgres", "pg"),
    ("postgresql", "pg"),
    ("cockroachdb", "pg"),
    ("redshift", "pg"),
    ("mysql", "mysql"),
    ("mysql2", "mysql2"),
    ("sqlite3", "sqlite3"),
    ("sqlite", "sqlite3"),
    ("better-sqlite3", "better-sqlite3"),
    ("mssql", "tedious"),
    ("oracledb", "oracledb"),
];

impl Plugin for Knex {
    fn name(&self) -> &'static str {
        "knex"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let Some(config) = contribution.config_file(context.root, &["knexfile"]) else {
            return;
        };
        // The knexfile is one configuration or one per environment.
        let mut environments = vec![&config];
        if let Value::Object(object) = &config {
            environments.extend(object.values().filter(|value| value.is_object()));
        }
        for (key, default) in [("migrations", "migrations"), ("seeds", "seeds")] {
            let mut directories: Vec<&str> = environments
                .iter()
                .flat_map(|environment| names(&environment[key]["directory"]))
                .collect();
            if directories.is_empty() {
                directories.push(default);
            }
            for glob in directories.into_iter().map(folder) {
                if !contribution.production.contains(&glob) {
                    contribution.production.push(glob);
                }
            }
        }
        for client in environments.iter().filter_map(|e| e["client"].as_str()) {
            let driver = DRIVERS
                .iter()
                .find(|(name, _)| *name == client)
                .map(|(_, driver)| driver.to_string())
                .or_else(|| context.declared.contains(client).then(|| client.into()));
            contribution.production_packages.extend(driver);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_migrations_and_seeds_of_every_environment_are_entries() {
        let dir = project(&[(
            "knexfile.js",
            r#"require("dotenv").config();
               module.exports = {
                   development: { client: "sqlite3", migrations: { directory: "./db/migrations" } },
                   staging: { client: "postgresql", migrations: { directory: ["./db/migrations", "./db/extra"] } },
                   production: { client: "mssql", connection: process.env.URL, seeds: { directory: "./db/seeds" } },
                   test: { client: "unknown" },
                   local: { client: "knex-custom-driver" },
                   other: 1
               };"#,
        )]);
        let found = setup(
            dir.path(),
            &declared(&["knex", "sqlite3", "knex-custom-driver"]),
            &json!({}),
        );
        assert_eq!(
            found.production,
            strings(&["db/migrations/**", "db/extra/**", "db/seeds/**"])
        );
        assert_eq!(found.files, strings(&["./knexfile.js"]));
        assert_eq!(
            found.production_packages,
            declared(&["knex-custom-driver", "pg", "sqlite3", "tedious"])
        );
    }

    #[test]
    fn without_directories_the_defaults_and_without_a_knexfile_nothing() {
        let dir = project(&[(
            "knexfile.ts",
            r#"export default { client: "better-sqlite3", migrations: { tableName: "m" } };"#,
        )]);
        let found = setup(dir.path(), &declared(&["knex"]), &json!({}));
        assert_eq!(found.production, strings(&["migrations/**", "seeds/**"]));
        assert_eq!(found.production_packages, declared(&["better-sqlite3"]));
        let dir = project(&[("knexfile.mjs", "export default async () => ({});")]);
        let found = setup(dir.path(), &declared(&["knex"]), &json!({}));
        assert_eq!(found.production, strings(&["migrations/**", "seeds/**"]));
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["knex"]), &json!({}));
        assert!(found.production.is_empty() && found.files.is_empty());
    }
}
