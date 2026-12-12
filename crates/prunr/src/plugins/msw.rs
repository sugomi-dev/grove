//! Mock Service Worker (`msw`): the worker `msw init` writes (`mockServiceWorker.js`, in each
//! `msw.workerDirectory` of `package.json`, or at the root) is test code the browser loads.

use super::{Context, Contribution, Plugin, names};

pub struct Msw;

impl Plugin for Msw {
    fn name(&self) -> &'static str {
        "msw"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let mut dirs = names(&context.manifest["msw"]["workerDirectory"]);
        if dirs.is_empty() {
            dirs.push(".");
        }
        for dir in dirs {
            let worker = std::path::Path::new(dir).join("mockServiceWorker.js");
            contribution.tests.push(super::normalize(&worker));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_worker_is_in_each_worker_directory_or_at_the_root() {
        let dir = project(&[]);
        let manifest = json!({ "msw": { "workerDirectory": ["./public", "apps/web/static/"] } });
        let found = setup(dir.path(), &declared(&["msw"]), &manifest);
        assert_eq!(
            found.tests,
            strings(&[
                "public/mockServiceWorker.js",
                "apps/web/static/mockServiceWorker.js"
            ])
        );
        let manifest = json!({ "msw": { "workerDirectory": "dist" } });
        let found = setup(dir.path(), &declared(&["msw"]), &manifest);
        assert_eq!(found.tests, strings(&["dist/mockServiceWorker.js"]));
        let found = setup(dir.path(), &declared(&["msw"]), &json!({}));
        assert_eq!(found.tests, strings(&["mockServiceWorker.js"]));
    }
}
