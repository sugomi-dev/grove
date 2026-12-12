//! eve: an agent is a folder of files the framework loads by name (`agent.ts`,
//! `instructions.ts`, `tools/**`, `subagents/*`, `extensions/*`...), at the root, in `agent/` or
//! in `agents/*/`: production entries. Its evals (`evals/**/*.eval.ts`) are test code.

use super::{Context, Contribution, Plugin};

pub struct Eve;

const EXTENSIONS: &str = "{js,jsx,ts,tsx,mjs,cjs,mts,cts}";

/// Where an agent can be.
const AGENTS: &[&str] = &["", "{agent,agents/*,agents/*/agent}/"];

/// Where a subagent of an agent can be, under the agent's folder.
const SUBAGENTS: &str = "{subagents/*,extensions/*/subagents/*}/";

impl Plugin for Eve {
    fn name(&self) -> &'static str {
        "eve"
    }

    fn contribute(&self, _context: &Context, contribution: &mut Contribution) {
        contribution.tests.extend([
            "{evals,agents/*/evals}/evals.config.ts".to_string(),
            "{evals,agents/*/evals}/**/*.eval.ts".to_string(),
        ]);
        let subagents: Vec<String> = AGENTS
            .iter()
            .map(|agent| format!("{agent}{SUBAGENTS}"))
            .collect();
        let mut extensions = Vec::new();
        for agent in AGENTS {
            contribution.production.extend(
                [
                    "{agent,instructions,instrumentation,memory,sandbox}",
                    "{instructions,instrumentation,memory}/*",
                    "{channels,connections,hooks,skills,tools,schedules}/**/*",
                    "subagents/*",
                ]
                .map(|files| format!("{agent}{files}.{EXTENSIONS}")),
            );
            extensions.push(format!("{agent}extensions/*"));
        }
        for subagent in &subagents {
            contribution.production.extend(
                [
                    "{agent,instructions,memory,sandbox}",
                    "{instructions,memory}/*",
                    "{connections,hooks,skills,tools}/**/*",
                    "subagents/*",
                ]
                .map(|files| format!("{subagent}{files}.{EXTENSIONS}")),
            );
            extensions.push(format!("{subagent}extensions/*"));
        }
        for root in AGENTS
            .iter()
            .map(|agent| agent.to_string())
            .chain(subagents)
        {
            contribution.production.extend(
                ["sandbox/sandbox", "sandbox/workspace/**/*"]
                    .map(|files| format!("{root}{files}.{EXTENSIONS}")),
            );
        }
        for extension in extensions {
            contribution.production.extend(
                [
                    "",
                    "/{extension,instructions}",
                    "/instructions/*",
                    "/{channels,connections,hooks,skills,tools,schedules}/**/*",
                    "/subagents/*",
                ]
                .map(|files| format!("{extension}{files}.{EXTENSIONS}")),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn agent_files_are_entries_and_evals_are_tests() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["eve"]), &json!({}));
        assert_eq!(found.tests.len(), 2);
        let globs: Vec<globset::GlobMatcher> = found
            .production
            .iter()
            .map(|glob| {
                globset::GlobBuilder::new(glob)
                    .literal_separator(true)
                    .build()
                    .unwrap()
                    .compile_matcher()
            })
            .collect();
        let entry = |path: &str| globs.iter().any(|glob| glob.is_match(path));
        for path in [
            "agent.ts",
            "tools/search/index.ts",
            "agents/a/instructions/x.md.ts",
            "agents/a/agent/sandbox/workspace/w/x.js",
            "agent/subagents/helper.ts",
            "subagents/s/tools/x.ts",
            "agents/a/extensions/e/subagents/s/memory.ts",
            "extensions/e.ts",
            "subagents/s/extensions/e/hooks/h.ts",
            "subagents/s/sandbox/sandbox.ts",
        ] {
            assert!(entry(path), "{path}");
        }
        for path in ["lib/x.ts", "agents/a/lib/x.ts", "subagents/s/channels/x.ts"] {
            assert!(!entry(path), "{path}");
        }
    }
}
