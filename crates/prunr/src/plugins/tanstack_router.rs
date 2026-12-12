//! TanStack Router: the route tree it generates (`src/routeTree.gen.ts`, or the
//! `generatedRouteTree` of `tsr.config.json`), which imports every route, and the router's own
//! files (`src/router.*`, `src/client.*`...) are production entries.

use super::{Context, Contribution, Plugin, source_file};

pub struct TanStackRouter;

/// The packages of the router, any of which enables it.
const PACKAGES: &[&str] = &[
    "@tanstack/react-router",
    "@tanstack/solid-router",
    "@tanstack/vue-router",
    "@tanstack/svelte-router",
    "@tanstack/router-cli",
    "@tanstack/router-plugin",
    "@tanstack/react-start",
    "@tanstack/solid-start",
];

impl Plugin for TanStackRouter {
    fn name(&self) -> &'static str {
        PACKAGES[0]
    }

    fn enabled(&self, context: &Context) -> bool {
        PACKAGES.iter().any(|name| context.declared.contains(*name))
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let config = contribution
            .read(context.root, "tsr.config.json")
            .unwrap_or_default();
        let tree = config["generatedRouteTree"]
            .as_str()
            .unwrap_or("src/routeTree.gen.ts");
        contribution
            .production
            .extend(source_file(context.root, tree));
        contribution
            .production
            .push("src/{router,start,client,server}.*".into());
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_generated_route_tree_and_the_router_files_are_entries() {
        let dir = project(&[("src/routeTree.gen.ts", ""), ("src/tree.ts", "")]);
        let found = setup(dir.path(), &declared(&["@tanstack/router-cli"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&["src/routeTree.gen.ts", "src/{router,start,client,server}.*"])
        );
        std::fs::write(
            dir.path().join("tsr.config.json"),
            r#"{ "generatedRouteTree": "./src/tree.ts" }"#,
        )
        .unwrap();
        let found = setup(
            dir.path(),
            &declared(&["@tanstack/react-router"]),
            &json!({}),
        );
        assert_eq!(found.production[0], "src/tree.ts");
        assert_eq!(found.files, strings(&["./tsr.config.json"]));
    }
}
