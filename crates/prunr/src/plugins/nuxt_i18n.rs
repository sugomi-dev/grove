//! `@nuxtjs/i18n`: the Vue I18n config (`i18n.config.*`, at the root or in `i18n/`) is loaded by
//! the module at runtime, so it is a production entry.

use super::{Context, Contribution, Plugin};

pub struct NuxtI18n;

impl Plugin for NuxtI18n {
    fn name(&self) -> &'static str {
        "@nuxtjs/i18n"
    }

    fn contribute(&self, _: &Context, contribution: &mut Contribution) {
        contribution.production.extend([
            "i18n.config.{js,mjs,ts}".to_string(),
            "i18n/i18n.config.{js,mjs,ts}".to_string(),
        ]);
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_i18n_config_is_an_entry() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["@nuxtjs/i18n"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&["i18n.config.{js,mjs,ts}", "i18n/i18n.config.{js,mjs,ts}"])
        );
    }
}
