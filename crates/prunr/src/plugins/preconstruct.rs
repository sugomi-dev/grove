//! Preconstruct: the `entrypoints` a package lists under `preconstruct` in its `package.json`
//! are files, or globs, of its `src` folder that it builds and publishes.

use super::{Context, Contribution, Plugin, names};

pub struct Preconstruct;

impl Plugin for Preconstruct {
    fn name(&self) -> &'static str {
        "@preconstruct/cli"
    }

    /// Also in a package of a monorepo, which lists its entry points but does not declare the
    /// tool its root runs.
    fn enabled(&self, context: &Context) -> bool {
        context.declared.contains(self.name()) || !context.manifest["preconstruct"].is_null()
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        if context.manifest["preconstruct"].is_null() {
            return;
        }
        contribution.packages.insert(self.name().to_string());
        let entrypoints = names(&context.manifest["preconstruct"]["entrypoints"]);
        contribution.production.extend(
            entrypoints
                .into_iter()
                .map(|path| format!("src/{}", path.trim_start_matches("./"))),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_entrypoints_are_in_src_and_a_package_listing_them_enables_it() {
        let dir = project(&[]);
        let manifest = json!({ "preconstruct": { "entrypoints": ["index.ts", "./icons/*.tsx"] } });
        let found = setup(dir.path(), &declared(&[]), &manifest);
        assert_eq!(
            found.production,
            strings(&["src/index.ts", "src/icons/*.tsx"])
        );
        assert!(found.packages.contains("@preconstruct/cli"));
        let found = setup(dir.path(), &declared(&["@preconstruct/cli"]), &json!({}));
        assert!(found.production.is_empty() && found.packages.is_empty());
    }
}
