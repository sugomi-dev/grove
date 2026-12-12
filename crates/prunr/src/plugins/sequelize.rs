//! Sequelize CLI: it runs every file in the migrations and seeders folders, and the `index.js`
//! it generates in the models folder loads every model by reading the folder: none of them is
//! imported, so all are production entries. `.sequelizerc` (tool code) can move the folders
//! (`migrations-path`, `seeders-path`, `models-path`) and the `config`.

use super::{Context, Contribution, Plugin, folder};

pub struct SequelizeCli;

/// The options of `.sequelizerc` that move a folder, and the folder by default.
const FOLDERS: &[(&str, &str)] = &[
    ("migrations-path", "migrations"),
    ("seeders-path", "seeders"),
    ("models-path", "models"),
];

impl Plugin for SequelizeCli {
    fn name(&self) -> &'static str {
        "sequelize-cli"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let rc = contribution.read(context.root, ".sequelizerc");
        let config = rc.clone().unwrap_or_default();
        let mut used = rc.is_some();
        for (option, default) in FOLDERS {
            let path = config[option].as_str().unwrap_or(default);
            used |= context.root.join(path).is_dir();
            contribution.production.push(folder(path));
        }
        // A JavaScript config is loaded by the CLI; JSON is no code.
        if let Some(path) = config["config"].as_str()
            && !path.ends_with(".json")
        {
            let path = super::normalize(std::path::Path::new(path));
            contribution.files.push(format!("./{path}"));
        }
        if used {
            contribution.packages.insert(self.name().into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn sequelizerc_moves_the_folders_and_names_the_config() {
        let dir = project(&[
            (
                ".sequelizerc",
                r#"const path = require("path");
                   module.exports = {
                       "migrations-path": path.resolve("db", "migrations"),
                       "seeders-path": path.resolve(__dirname, "db", "seeders"),
                       "models-path": "./src/models",
                       config: path.resolve("config", "database.js")
                   };"#,
            ),
            ("db/migrations/001-init.js", ""),
        ]);
        let found = setup(dir.path(), &declared(&["sequelize-cli"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&["db/migrations/**", "db/seeders/**", "src/models/**"])
        );
        assert_eq!(
            found.files,
            strings(&["./.sequelizerc", "./config/database.js"])
        );
        assert_eq!(found.packages, declared(&["sequelize-cli"]));
    }

    #[test]
    fn without_sequelizerc_the_default_folders_and_a_json_config() {
        let dir = project(&[("migrations/001-init.js", "")]);
        let found = setup(dir.path(), &declared(&["sequelize-cli"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&["migrations/**", "seeders/**", "models/**"])
        );
        assert!(found.files.is_empty());
        assert_eq!(found.packages, declared(&["sequelize-cli"]));
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["sequelize-cli"]), &json!({}));
        assert!(found.packages.is_empty());
    }
}
