//! Trigger.dev: the files of the task folders (the `dirs` of `trigger.config.*`, else every
//! folder named `trigger`) are production entries its worker loads.

use std::path::Path;

use super::{Context, Contribution, Plugin, names, normalize};

pub struct TriggerDev;

impl Plugin for TriggerDev {
    fn name(&self) -> &'static str {
        "@trigger.dev/sdk"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let config = contribution
            .config_file(context.root, &["trigger.config"])
            .unwrap_or_default();
        let mut folders: Vec<String> = names(&config["dirs"])
            .into_iter()
            .map(|folder| normalize(Path::new(folder)))
            .collect();
        if folders.is_empty() {
            folders.push("**/trigger".into());
        }
        for folder in folders {
            contribution
                .production
                .push(format!("{folder}/**/*.{{ts,tsx,mts,cts,js,jsx,mjs,cjs}}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_task_folders_are_entries() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["@trigger.dev/sdk"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&["**/trigger/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}"])
        );
        let dir = project(&[(
            "trigger.config.ts",
            r#"export default defineConfig({ project: "p", dirs: ["./src/jobs", "./tasks/"] });"#,
        )]);
        let found = setup(dir.path(), &declared(&["@trigger.dev/sdk"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&[
                "src/jobs/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}",
                "tasks/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}",
            ])
        );
        assert_eq!(found.files, strings(&["./trigger.config.ts"]));
    }
}
