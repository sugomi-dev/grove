//! Firebase: `firebase emulators:exec "npm test"` runs a command against the emulators, read like
//! a script. The CLI can be installed globally, so the scripts are read whatever the project
//! declares.

use super::{Context, Contribution, Plugin};

pub struct Firebase;

/// Its flags that take no value.
const BOOLEANS: &[&str] = &[
    "debug",
    "interactive",
    "i",
    "json",
    "j",
    "non-interactive",
    "ui",
];

impl Plugin for Firebase {
    fn name(&self) -> &'static str {
        "firebase-tools"
    }

    fn enabled(&self, _context: &Context) -> bool {
        true
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        for binary in ["firebase", "firebase-tools"] {
            let commands = context.wrapped(binary, &["emulators:exec"], BOOLEANS);
            contribution
                .scripts
                .extend(commands.into_iter().map(|words| words[0].clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_command_emulators_exec_runs_is_a_script() {
        let dir = project(&[]);
        let manifest = json!({
            "scripts": {
                "test": "firebase emulators:exec --only firestore --ui \"jest --ci\"",
                "e2e": "firebase-tools emulators:exec --project=x -- 'node e2e.js'",
                "deploy": "firebase deploy",
                "bare": "firebase emulators:exec --only"
            }
        });
        let found = setup(dir.path(), &declared(&[]), &manifest);
        assert_eq!(found.scripts, strings(&["jest --ci", "node e2e.js"]));
    }
}
