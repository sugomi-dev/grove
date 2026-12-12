//! Web component libraries register a class as a custom element by a decorator: the browser
//! creates it from the tag, so its export is used without an import. Lit's `@customElement` (from
//! `lit`, `lit-element` or `@lit/reactive-element`), FAST's `@customElement` and Catalyst's
//! `@controller`. A class FAST registers with `X.define(...)` is used in its own file already.

use super::{Context, Contribution, Plugin};

/// A library whose decorator registers a custom element.
pub struct CustomElements {
    /// The package that enables it.
    name: &'static str,
    /// The packages that export the decorator.
    packages: &'static [&'static str],
    decorator: &'static str,
}

pub const LIT: CustomElements = CustomElements {
    name: "lit",
    packages: &["lit", "lit-element", "@lit/reactive-element"],
    decorator: "customElement",
};

pub const FAST: CustomElements = CustomElements {
    name: "@microsoft/fast-element",
    packages: &["@microsoft/fast-element"],
    decorator: "customElement",
};

pub const CATALYST: CustomElements = CustomElements {
    name: "@github/catalyst",
    packages: &["@github/catalyst"],
    decorator: "controller",
};

impl Plugin for CustomElements {
    fn name(&self) -> &'static str {
        self.name
    }

    fn enabled(&self, context: &Context) -> bool {
        self.packages
            .iter()
            .any(|name| context.declared.contains(*name))
    }

    fn contribute(&self, _: &Context, contribution: &mut Contribution) {
        for package in self.packages {
            let registration = (package.to_string(), self.decorator.to_string());
            contribution.registering.push(registration);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn each_library_registers_by_its_decorator() {
        let dir = project(&[]);
        let packages = declared(&["lit-element", "@github/catalyst"]);
        let found = setup(dir.path(), &packages, &json!({}));
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(
            found.registering,
            [
                pair("lit", "customElement"),
                pair("lit-element", "customElement"),
                pair("@lit/reactive-element", "customElement"),
                pair("@github/catalyst", "controller"),
            ]
        );
    }
}
