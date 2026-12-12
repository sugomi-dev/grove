//! UnoCSS: its configuration (`uno.config.*`, `unocss.config.*`), and `uno.css`, the module
//! with the generated styles (`virtual:uno.css`), which UnoCSS provides.

use super::{Context, Contribution, Plugin};

pub struct UnoCss;

impl Plugin for UnoCss {
    fn name(&self) -> &'static str {
        "unocss"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        contribution.config_file(context.root, &["uno.config", "unocss.config"]);
        contribution.alias("uno.css", "unocss");
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn its_config_is_loaded_and_uno_css_is_unocss() {
        let dir = project(&[("unocss.config.ts", "export default {};")]);
        let found = setup(dir.path(), &declared(&["unocss"]), &json!({}));
        assert_eq!(found.files, strings(&["./unocss.config.ts"]));
        assert_eq!(found.aliases[0].apply("uno.css").as_deref(), Some("unocss"));
    }
}
