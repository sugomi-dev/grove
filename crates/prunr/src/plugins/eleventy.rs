//! Eleventy: its config (`.eleventy.js`, `eleventy.config.*`), the JavaScript templates
//! (`*.11ty.js`) and the global data files (`_data/**`) are loaded without an `import`: they are
//! production entries, since they build the site.

use super::{Context, Contribution, Plugin};

pub struct Eleventy;

/// What Eleventy loads by convention.
const ENTRIES: &[&str] = &[
    ".eleventy.*",
    "eleventy.config.*",
    "**/*.11ty.*",
    "**/_data/**",
];

impl Plugin for Eleventy {
    fn name(&self) -> &'static str {
        "@11ty/eleventy"
    }

    fn contribute(&self, _context: &Context, contribution: &mut Contribution) {
        contribution
            .production
            .extend(ENTRIES.iter().map(|glob| glob.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_config_templates_and_data_files_are_entries() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["@11ty/eleventy"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&[
                ".eleventy.*",
                "eleventy.config.*",
                "**/*.11ty.*",
                "**/_data/**"
            ])
        );
    }
}
