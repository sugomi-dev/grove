//! Relay: the compiler writes the artifacts of each `graphql` tag into `artifactDirectory`, or
//! next to it in `__generated__`, and the Babel, SWC or Vite plugin turns the tag into an import
//! of them. Its configuration is `relay` in `package.json` or `relay.config.*`, for one project
//! or for each of its `projects`.

use serde_json::Value;

use super::{Context, Contribution, Plugin, folder};

pub struct Relay;

/// The packages that turn a `graphql` tag into an import of its artifact, and the compiler.
const ENABLERS: &[&str] = &[
    "relay-compiler",
    "babel-plugin-relay",
    "@swc/plugin-relay",
    "vite-plugin-relay",
];

impl Plugin for Relay {
    fn name(&self) -> &'static str {
        "relay-compiler"
    }

    fn enabled(&self, context: &Context) -> bool {
        ENABLERS.iter().any(|name| context.declared.contains(*name))
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let config = match &context.manifest["relay"] {
            Value::Null => contribution.config_file(context.root, &["relay.config"]),
            config => Some(config.clone()),
        };
        let Some(config) = config else {
            return;
        };
        let projects = match &config["projects"] {
            Value::Object(projects) => projects.values().collect(),
            _ => vec![&config],
        };
        for project in projects {
            contribution
                .production
                .push(match project["artifactDirectory"].as_str() {
                    Some(directory) => folder(directory),
                    None => "**/__generated__/*".to_string(),
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_artifacts_of_each_project_are_production_entries() {
        let dir = project(&[]);
        let manifest = json!({
            "relay": { "projects": { "web": { "artifactDirectory": "./src/__relay__" }, "admin": {} } }
        });
        let found = setup(dir.path(), &declared(&["vite-plugin-relay"]), &manifest);
        assert_eq!(
            found.production,
            strings(&["src/__relay__/**", "**/__generated__/*"])
        );
        let dir = project(&[("relay.config.json", r#"{ "src": "./src" }"#)]);
        let found = setup(dir.path(), &declared(&["babel-plugin-relay"]), &json!({}));
        assert_eq!(found.production, strings(&["**/__generated__/*"]));
        assert_eq!(found.files, strings(&["./relay.config.json"]));
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["relay-compiler"]), &json!({}));
        assert!(found.production.is_empty());
    }
}
