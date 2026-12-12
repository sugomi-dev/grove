//! Convex: every file of its functions folder (`convex/`, or the `functions` of `convex.json`)
//! is a production entry, deployed and called by name.

use std::path::Path;

use super::{Context, Contribution, Plugin, normalize};

pub struct Convex;

impl Plugin for Convex {
    fn name(&self) -> &'static str {
        "convex"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let source = std::fs::read_to_string(context.root.join("convex.json")).unwrap_or_default();
        let config: serde_json::Value = serde_json::from_str(&source).unwrap_or_default();
        let folder = config["functions"].as_str().unwrap_or("convex");
        let folder = normalize(Path::new(folder));
        contribution
            .production
            .push(format!("{folder}/**/*.{{js,ts}}"));
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_functions_folder_is_an_entry() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["convex"]), &json!({}));
        assert_eq!(found.production, strings(&["convex/**/*.{js,ts}"]));
        let dir = project(&[("convex.json", r#"{ "functions": "./src/convex/" }"#)]);
        let found = setup(dir.path(), &declared(&["convex"]), &json!({}));
        assert_eq!(found.production, strings(&["src/convex/**/*.{js,ts}"]));
    }
}
