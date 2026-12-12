//! Quasar (`@quasar/app-vite`, `@quasar/app-webpack`, `@quasar/app`): the CLI builds the app
//! from files it finds by convention (the root component, the router, the store, the service
//! worker, the Electron and SSR entries) and from what `quasar.config.*` names: the `sourceFiles`
//! that replace the conventional ones, the `boot` files (in `src/boot/`) and the `css` (in
//! `src/css/`); a `~` before a name makes it a package. The config is usually a function passed
//! to `configure` or `defineConfig`: the object it returns is read. `#q-app/...` is the CLI's own
//! module, and `vue` is used in production: Quasar is built on it.

use std::path::Path;

use serde_json::Value;

use super::{Context, Contribution, Plugin};

pub struct Quasar;

/// The packages of the CLI, any of which enables the plugin.
const APPS: &[&str] = &["@quasar/app-vite", "@quasar/app-webpack", "@quasar/app"];

/// Where Quasar looks for its configuration.
const CONFIGS: &[&str] = &[
    "quasar.config.js",
    "quasar.config.cjs",
    "quasar.config.mjs",
    "quasar.config.ts",
    "quasar.conf.js",
];

/// The keys of `sourceFiles` and the files Quasar uses when the key is not there.
const SOURCE_FILES: &[(&str, &[&str])] = &[
    ("rootComponent", &["src/App.vue"]),
    ("router", &["src/router/index.{js,ts}"]),
    (
        "store",
        &["src/stores/index.{js,ts}", "src/store/index.{js,ts}"],
    ),
    (
        "pwaRegisterServiceWorker",
        &[
            "src-pwa/register-service-worker.{js,ts}",
            "src-pwa/register-sw.{js,ts}",
        ],
    ),
    (
        "pwaServiceWorker",
        &[
            "src-pwa/custom-service-worker.{js,ts}",
            "src-pwa/sw/custom-sw.{js,ts}",
        ],
    ),
    ("electronMain", &["src-electron/electron-main.{js,ts}"]),
];

/// The entries of the other modes, which no key changes.
const ENTRIES: &[&str] = &[
    "src-electron/electron-preload.{js,ts}",
    "src-ssr/server.{js,ts}",
    "src-ssr/middlewares/*.{js,ts}",
    "src-bex/**/*.{js,ts}",
];

impl Plugin for Quasar {
    fn name(&self) -> &'static str {
        APPS[0]
    }

    fn enabled(&self, context: &Context) -> bool {
        APPS.iter().any(|name| context.declared.contains(*name))
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let app = APPS
            .iter()
            .find(|name| context.declared.contains(**name))
            .unwrap_or(&APPS[0]);
        contribution.alias("#q-app", &format!("{app}/exports"));
        contribution.production_packages.insert("vue".to_string());
        let config = CONFIGS
            .iter()
            .find_map(|name| {
                let source = std::fs::read_to_string(context.root.join(name)).ok()?;
                contribution.files.push(format!("./{name}"));
                contribution.packages.insert(app.to_string());
                let path = Path::new(name);
                super::static_config(&source, path)
                    .or_else(|| super::static_config::returned_config(&source, path))
            })
            .unwrap_or_default();
        for (key, defaults) in SOURCE_FILES {
            match config["sourceFiles"][key].as_str() {
                Some(path) => entry(context, path, contribution),
                None => contribution
                    .production
                    .extend(defaults.iter().map(|glob| glob.to_string())),
            }
        }
        contribution
            .production
            .extend(ENTRIES.iter().map(|glob| glob.to_string()));
        let named = |key: &str| match &config[key] {
            Value::Array(items) => items.clone(),
            _ => Vec::new(),
        };
        for boot in named("boot") {
            if let Some(name) = boot.as_str().or_else(|| boot["path"].as_str()) {
                file_or_package(context, "src/boot", name, contribution);
            }
        }
        for css in named("css") {
            if let Some(name) = css.as_str() {
                file_or_package(context, "src/css", name, contribution);
            }
        }
    }
}

/// A production entry the config names, relative to the root, if it exists.
fn entry(context: &Context, path: &str, contribution: &mut Contribution) {
    if let Some(file) = super::source_file(context.root, path) {
        contribution.production.push(globset::escape(&file));
    }
}

/// A file of `folder` (`axios` is `src/boot/axios.ts`), or after a `~` a package.
fn file_or_package(context: &Context, folder: &str, name: &str, contribution: &mut Contribution) {
    match name.strip_prefix('~') {
        Some(package) => {
            let package = sugomi_core::resolve::package_name(package).to_string();
            contribution.production_packages.insert(package);
        }
        None => entry(context, &format!("{folder}/{name}"), contribution),
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn source_files_boot_files_and_css_are_entries_or_packages() {
        let dir = project(&[
            (
                "quasar.config.js",
                r#"const { configure } = require("quasar/wrappers");
                   module.exports = configure(function (ctx) {
                     return {
                       sourceFiles: { router: "src/routes.ts", store: "src/gone.ts" },
                       boot: ["axios", { path: "i18n", server: false }, "~boot-pkg/x", 1, { path: 2 }],
                       css: ["app.css", "~@quasar/extras/roboto.css", 3],
                     };
                   });"#,
            ),
            ("src/routes.ts", ""),
            ("src/boot/axios.ts", ""),
            ("src/boot/i18n.js", ""),
            ("src/css/app.css", ""),
        ]);
        let found = setup(dir.path(), &declared(&["@quasar/app-webpack"]), &json!({}));
        assert!(found.production.contains(&"src/routes.ts".to_string()));
        assert!(
            !found
                .production
                .iter()
                .any(|glob| glob.contains("router/index"))
        );
        assert!(!found.production.iter().any(|glob| glob.contains("store")));
        assert!(found.production.contains(&"src/App.vue".to_string()));
        assert!(
            found
                .production
                .contains(&"src-ssr/server.{js,ts}".to_string())
        );
        for file in ["src/boot/axios.ts", "src/boot/i18n.js", "src/css/app.css"] {
            assert!(found.production.contains(&file.to_string()), "{file}");
        }
        assert_eq!(
            found.production_packages,
            declared(&["@quasar/extras", "boot-pkg", "vue"])
        );
        assert_eq!(found.files, strings(&["./quasar.config.js"]));
        assert_eq!(found.packages, declared(&["@quasar/app-webpack"]));
        assert_eq!(
            found.aliases[0].apply("#q-app/wrappers").as_deref(),
            Some("@quasar/app-webpack/exports/wrappers")
        );
    }

    #[test]
    fn without_a_config_the_conventional_files_are_entries() {
        let dir = project(&[("quasar.conf.js", "module.exports = { boot: 'x' };")]);
        let found = setup(dir.path(), &declared(&["@quasar/app"]), &json!({}));
        assert!(
            found
                .production
                .contains(&"src/router/index.{js,ts}".to_string())
        );
        assert_eq!(found.files, strings(&["./quasar.conf.js"]));
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["@quasar/app-vite"]), &json!({}));
        assert!(found.production.contains(&"src/App.vue".to_string()));
        assert!(found.files.is_empty() && found.packages.is_empty());
    }
}
