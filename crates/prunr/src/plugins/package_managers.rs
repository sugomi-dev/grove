//! pnpm and Yarn: the hooks and plugins they load (`.pnpmfile.cjs`, `yarn.config.cjs`, the
//! plugins and release in `.yarnrc.yml`), and the peer dependencies their `packageExtensions`
//! add to installed packages, which are installed for them.

use serde_json::Value;

use super::{Context, Contribution, Plugin, yaml};

pub struct Pnpm;

pub struct Yarn;

/// Whether `package.json` names the manager in `packageManager` (`pnpm@9.0.0`) or one of
/// `files` exists.
fn uses(context: &Context, manager: &str, files: &[&str]) -> bool {
    let named = context.manifest["packageManager"].as_str();
    named.is_some_and(|named| named.starts_with(&format!("{manager}@")))
        || files.iter().any(|name| context.root.join(name).is_file())
}

/// The peer dependencies the `packageExtensions` of a configuration add.
fn extended_peers(extensions: &Value, contribution: &mut Contribution) {
    let Value::Object(extensions) = extensions else {
        return;
    };
    for extension in extensions.values() {
        if let Value::Object(peers) = &extension["peerDependencies"] {
            contribution.packages.extend(peers.keys().cloned());
        }
    }
}

impl Plugin for Pnpm {
    fn name(&self) -> &'static str {
        "pnpm"
    }

    fn enabled(&self, context: &Context) -> bool {
        uses(context, "pnpm", &["pnpm-lock.yaml", "pnpm-workspace.yaml"])
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        for name in [".pnpmfile.cjs", ".pnpmfile.mjs"] {
            contribution.module(context.root, name);
        }
        extended_peers(&context.manifest["pnpm"]["packageExtensions"], contribution);
        let workspace =
            std::fs::read_to_string(context.root.join("pnpm-workspace.yaml")).unwrap_or_default();
        contribution
            .packages
            .extend(yaml::children(&workspace, "peerDependencies"));
    }
}

impl Plugin for Yarn {
    fn name(&self) -> &'static str {
        "yarn"
    }

    fn enabled(&self, context: &Context) -> bool {
        uses(context, "yarn", &["yarn.lock", ".yarnrc.yml"])
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        contribution.module(context.root, "yarn.config.cjs");
        let config = std::fs::read_to_string(context.root.join(".yarnrc.yml")).unwrap_or_default();
        // The release it runs and its plugins: a path, or a `path:` with a `spec:`.
        for path in yaml::values(&config, &["yarnPath", "plugins", "path"])
            .into_iter()
            .flatten()
        {
            contribution
                .files
                .push(format!("./{}", path.trim_start_matches("./")));
        }
        contribution
            .packages
            .extend(yaml::children(&config, "peerDependencies"));
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn pnpm_loads_its_pnpmfile_and_extends_peers() {
        let dir = project(&[
            (
                ".pnpmfile.cjs",
                "const fs = require('fs');\nconst x = require('./hooks/x');\nrequire('semver');",
            ),
            (
                "pnpm-workspace.yaml",
                "packages:\n  - apps/*\npackageExtensions:\n  a@1:\n    peerDependencies:\n      b: '*'\n",
            ),
        ]);
        let manifest = json!({
            "pnpm": { "packageExtensions": { "c": { "peerDependencies": { "d": "*" } }, "e": {} } }
        });
        let found = setup(dir.path(), &declared(&[]), &manifest);
        assert_eq!(found.files, strings(&["./.pnpmfile.cjs", "./hooks/x"]));
        assert_eq!(found.packages, declared(&["b", "d", "semver"]));
        let dir = project(&[]);
        let manifest =
            json!({ "packageManager": "pnpm@9.0.0", "pnpm": { "packageExtensions": 1 } });
        let found = setup(dir.path(), &declared(&[]), &manifest);
        assert!(found.packages.is_empty());
    }

    #[test]
    fn yarn_loads_its_constraints_release_and_plugins_and_extends_peers() {
        let dir = project(&[
            ("yarn.config.cjs", "module.exports = {"),
            (
                ".yarnrc.yml",
                "yarnPath: .yarn/releases/yarn.cjs\nplugins:\n  - path: .yarn/plugins/a.cjs\n    \
                 spec: a\n  - ./tools/b.cjs\npackageExtensions:\n  x@*:\n    peerDependencies:\n      \
                 y: '*'\n",
            ),
        ]);
        let found = setup(dir.path(), &declared(&[]), &json!({}));
        assert_eq!(
            found.files,
            strings(&[
                "./yarn.config.cjs",
                "./.yarn/releases/yarn.cjs",
                "./.yarn/plugins/a.cjs",
                "./tools/b.cjs",
            ])
        );
        assert_eq!(found.packages, declared(&["y"]));
        let manifest = json!({ "packageManager": "yarn@4.0.0" });
        let found = setup(project(&[]).path(), &declared(&[]), &manifest);
        assert!(found.files.is_empty());
    }
}
