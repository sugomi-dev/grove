//! Vike: the `+` files of `pages/` and `renderer/` (`+Page.tsx`, `+config.ts`, `+data.ts`...)
//! are what Vike loads, at the root or one folder down.

use super::{Context, Contribution, Plugin};

pub struct Vike;

/// The files Vike loads, from a folder at the root.
const FILES: &str = "{pages,renderer}/**/+*.{js,jsx,ts,tsx,vue,react,solid}";

impl Plugin for Vike {
    fn name(&self) -> &'static str {
        "vike"
    }

    fn contribute(&self, _: &Context, contribution: &mut Contribution) {
        contribution
            .production
            .extend([FILES.to_string(), format!("*/{FILES}")]);
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_plus_files_are_entries() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["vike"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&[
                "{pages,renderer}/**/+*.{js,jsx,ts,tsx,vue,react,solid}",
                "*/{pages,renderer}/**/+*.{js,jsx,ts,tsx,vue,react,solid}",
            ])
        );
    }
}
