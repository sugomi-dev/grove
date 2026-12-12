//! Playwright component testing (`@playwright/experimental-ct-react`, `-vue`, `-svelte`...): its
//! configuration (`playwright-ct.config.*`) is read like Playwright's, and the page that mounts
//! the components (`playwright/index.*`, in `use.ctTemplateDir`) is test code.

use std::path::Path;

use super::{Context, Contribution, Plugin, playwright};

pub struct PlaywrightCt;

impl Plugin for PlaywrightCt {
    fn name(&self) -> &'static str {
        "playwright-ct"
    }

    fn enabled(&self, context: &Context) -> bool {
        context.declared.iter().any(|package| ct(package))
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let config = contribution.config_file(context.root, &["playwright-ct.config"]);
        // With a configuration, the package that runs it is used: `playwright test` is its
        // binary only through `@playwright/test`.
        if config.is_some() {
            let ct = context.declared.iter().filter(|package| ct(package));
            contribution.packages.extend(ct.cloned());
        }
        let config = config.unwrap_or_default();
        playwright::configure(&config, Path::new(""), contribution);
        let template = config["use"]["ctTemplateDir"]
            .as_str()
            .unwrap_or("playwright");
        let template = super::normalize(Path::new(template));
        contribution.tests.push(format!("{template}/index.*"));
    }
}

/// Whether a package is Playwright for components of a framework.
fn ct(package: &str) -> bool {
    package.starts_with("@playwright/experimental-ct-")
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_ct_config_and_the_template_page_are_test_code() {
        let dir = project(&[(
            "playwright-ct.config.ts",
            r#"export default { testDir: "./ct", use: { ctTemplateDir: "./ct/template" } };"#,
        )]);
        let ct = declared(&["@playwright/experimental-ct-vue"]);
        let found = setup(dir.path(), &ct, &json!({}));
        assert_eq!(
            found.tests,
            strings(&["ct/**", "ct/**/*.{spec,test}.*", "ct/template/index.*"])
        );
        assert_eq!(found.files, strings(&["./playwright-ct.config.ts"]));
        assert_eq!(found.packages, ct);
        let dir = project(&[]);
        let found = setup(dir.path(), &ct, &json!({}));
        assert_eq!(
            found.tests,
            strings(&["**/*.{spec,test}.*", "playwright/index.*"])
        );
        assert!(found.packages.is_empty());
        let found = setup(dir.path(), &declared(&["@playwright/test"]), &json!({}));
        assert!(!found.tests.contains(&"playwright/index.*".to_string()));
    }
}
