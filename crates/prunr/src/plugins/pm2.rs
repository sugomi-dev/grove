//! PM2: the `script` of each app in its ecosystem file (`ecosystem.config.*`, tool code, or the
//! one a script starts with `pm2 start`/`pm2-runtime start`) is a production entry, looked up in
//! the sources when it is in a build folder (`dist/server.js`). A file a script starts directly
//! (`pm2 start server.js`) is one too.

use serde_json::Value;

use super::{Context, Contribution, Plugin, source_file};

pub struct Pm2;

impl Plugin for Pm2 {
    fn name(&self) -> &'static str {
        "pm2"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let mut configs = Vec::new();
        configs.extend(contribution.config_file(context.root, &["ecosystem.config"]));
        let started = ["pm2", "pm2-runtime"]
            .iter()
            .flat_map(|runner| context.arguments(runner))
            .filter(|arguments| arguments.first().is_some_and(|word| word == "start"))
            .filter_map(|arguments| arguments.get(1).cloned());
        for name in started {
            if name.ends_with(".json") || name.contains(".config.") {
                configs.extend(contribution.read(context.root, &name));
            } else {
                contribution
                    .production
                    .extend(source_file(context.root, &name));
            }
        }
        if configs.is_empty() {
            return;
        }
        contribution.production_packages.insert(self.name().into());
        for config in &configs {
            let Value::Array(apps) = &config["apps"] else {
                continue;
            };
            for app in apps {
                let Some(script) = app["script"].as_str() else {
                    continue;
                };
                let cwd = app["cwd"].as_str().unwrap_or(".");
                let path = format!("{cwd}/{script}");
                contribution
                    .production
                    .extend(source_file(context.root, &path));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_script_of_each_app_of_the_ecosystem_is_an_entry() {
        let dir = project(&[
            (
                "ecosystem.config.js",
                r#"module.exports = { apps: [
                    { name: "api", script: "./dist/server.js" },
                    { name: "worker", script: "worker.js", cwd: "jobs" },
                    { name: "npm", script: "npm", args: "start" },
                    { name: "nothing" }
                ] };"#,
            ),
            ("src/server.ts", ""),
            ("jobs/worker.js", ""),
        ]);
        let found = setup(dir.path(), &declared(&["pm2"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&["src/server.ts", "jobs/worker.js"])
        );
        assert_eq!(found.files, strings(&["./ecosystem.config.js"]));
        assert_eq!(found.production_packages, declared(&["pm2"]));
    }

    #[test]
    fn the_config_or_file_a_script_starts_and_nothing_without_one() {
        let dir = project(&[
            ("pm2.json", r#"{ "apps": [{ "script": "a.js" }] }"#),
            ("a.js", ""),
            ("b.ts", ""),
            ("other.config.js", "module.exports = async () => ({});"),
        ]);
        let manifest = json!({ "scripts": {
            "start": "pm2-runtime start pm2.json",
            "b": "pm2 start b.ts --name b",
            "logs": "pm2 logs",
            "other": "pm2 start other.config.js",
            "gone": "pm2 start gone.js"
        } });
        let found = setup(dir.path(), &declared(&["pm2"]), &manifest);
        assert_eq!(found.production, strings(&["b.ts", "a.js"]));
        assert_eq!(found.files, strings(&["./other.config.js", "./pm2.json"]));
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["pm2"]), &json!({}));
        assert!(found.production.is_empty() && found.production_packages.is_empty());
    }
}
