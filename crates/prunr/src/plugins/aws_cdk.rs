//! AWS CDK: `cdk.json` names the command that runs the app (`app`, and `build` before it), whose
//! file defines the infrastructure the CLI deploys: a production entry. Its `plugin` list names
//! packages the CLI loads.

use super::{Context, Contribution, Plugin, names, source_file};

pub struct AwsCdk;

impl Plugin for AwsCdk {
    fn name(&self) -> &'static str {
        "aws-cdk"
    }

    fn enabled(&self, context: &Context) -> bool {
        ["aws-cdk", "aws-cdk-lib"]
            .iter()
            .any(|package| context.declared.contains(*package))
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let source = std::fs::read_to_string(context.root.join("cdk.json")).unwrap_or_default();
        let config: serde_json::Value = serde_json::from_str(&source).unwrap_or_default();
        if config.is_null() {
            return;
        }
        contribution.packages.insert(self.name().into());
        for key in ["build", "app"] {
            let Some(command) = config[key].as_str() else {
                continue;
            };
            // Of the arguments that can name the file a command runs, the first that is one.
            for run in crate::scripts::files(command) {
                let file = run
                    .candidates
                    .iter()
                    .find_map(|candidate| source_file(context.root, candidate));
                contribution.production.extend(file);
            }
            contribution.scripts.push(command.to_string());
        }
        for plugin in names(&config["plugin"]) {
            contribution.reference(plugin);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_app_is_an_entry_and_the_plugins_are_used() {
        let dir = project(&[
            (
                "cdk.json",
                r#"{
                    "app": "npx ts-node --prefer-ts-exts bin/app.ts",
                    "build": "npm run build",
                    "plugin": ["cdk-plugin-assume-role"]
                }"#,
            ),
            ("bin/app.ts", ""),
        ]);
        let found = setup(dir.path(), &declared(&["aws-cdk-lib"]), &json!({}));
        assert_eq!(found.production, strings(&["bin/app.ts"]));
        assert_eq!(
            found.scripts,
            strings(&["npm run build", "npx ts-node --prefer-ts-exts bin/app.ts"])
        );
        assert_eq!(
            found.packages,
            declared(&["aws-cdk", "cdk-plugin-assume-role"])
        );
        let dir = project(&[("cdk.json", r#"{ "app": "cdk.out" }"#)]);
        let found = setup(dir.path(), &declared(&["aws-cdk"]), &json!({}));
        assert_eq!(found.production, strings(&[]));
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["aws-cdk"]), &json!({}));
        assert_eq!(found, Default::default());
    }
}
