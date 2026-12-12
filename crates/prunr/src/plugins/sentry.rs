//! Sentry for Next.js: the SDK's config files (`sentry.client.config.*`,
//! `sentry.server.config.*`, `sentry.edge.config.*`) and the instrumentation hooks that load them
//! (`instrumentation.*`, `instrumentation-client.*`, also in `src/`) are production entries.

use super::{Context, Contribution, Plugin};

pub struct SentryNext;

/// The files the SDK and Next.js load by convention.
const ENTRIES: &[&str] = &[
    "sentry.client.config.*",
    "sentry.server.config.*",
    "sentry.edge.config.*",
    "instrumentation.*",
    "instrumentation-client.*",
    "src/instrumentation.*",
    "src/instrumentation-client.*",
];

impl Plugin for SentryNext {
    fn name(&self) -> &'static str {
        "@sentry/nextjs"
    }

    fn contribute(&self, _context: &Context, contribution: &mut Contribution) {
        contribution
            .production
            .extend(ENTRIES.iter().map(|glob| glob.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_sentry_configs_and_the_instrumentation_are_entries() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["@sentry/nextjs"]), &json!({}));
        assert_eq!(
            found.production,
            strings(&[
                "sentry.client.config.*",
                "sentry.server.config.*",
                "sentry.edge.config.*",
                "instrumentation.*",
                "instrumentation-client.*",
                "src/instrumentation.*",
                "src/instrumentation-client.*",
            ])
        );
    }
}
