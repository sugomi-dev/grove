//! Libraries that run commands from the code: execa (`` $`tsc` ``, `execa("tsx", ["x.ts"])`,
//! `execaNode("x.js")`), nano-spawn (`spawn("tsx", ["x.ts"])`) and zx (`` $`tsc` ``, also the
//! global `$` of a script `zx` runs). The binaries the commands call are used and the files they
//! run are entries, like those of the scripts of `package.json`.

use super::{Context, Contribution, Plugin};

pub struct Execa;

pub struct NanoSpawn;

pub struct Zx;

/// The functions of a library that run commands, with the binary each runs first.
fn functions(contribution: &mut Contribution, library: &str, functions: &[(&str, &str)]) {
    contribution
        .command_functions
        .extend(functions.iter().map(|(function, binary)| {
            (
                library.to_string(),
                function.to_string(),
                binary.to_string(),
            )
        }));
}

impl Plugin for Execa {
    fn name(&self) -> &'static str {
        "execa"
    }

    fn contribute(&self, _context: &Context, contribution: &mut Contribution) {
        let runs = [
            ("$", ""),
            ("$sync", ""),
            ("execa", ""),
            ("execaSync", ""),
            ("execaCommand", ""),
            ("execaCommandSync", ""),
            ("execaNode", "node"),
        ];
        functions(contribution, "execa", &runs);
    }
}

impl Plugin for NanoSpawn {
    fn name(&self) -> &'static str {
        "nano-spawn"
    }

    fn contribute(&self, _context: &Context, contribution: &mut Contribution) {
        functions(contribution, "nano-spawn", &[("spawn", "")]);
    }
}

impl Plugin for Zx {
    fn name(&self) -> &'static str {
        "zx"
    }

    fn contribute(&self, _context: &Context, contribution: &mut Contribution) {
        functions(contribution, "zx", &[("$", "")]);
        // A script `zx` runs has `$` as a global.
        functions(contribution, "", &[("$", "")]);
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn each_library_names_the_functions_that_run_commands() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["nano-spawn", "zx"]), &json!({}));
        let function =
            |library: &str, name: &str| (library.to_string(), name.to_string(), String::new());
        assert_eq!(
            found.command_functions,
            [
                function("nano-spawn", "spawn"),
                function("zx", "$"),
                function("", "$")
            ]
        );
        let found = setup(dir.path(), &declared(&["execa"]), &json!({}));
        assert_eq!(found.command_functions.len(), 7);
        assert!(found.command_functions.contains(&(
            "execa".to_string(),
            "execaNode".to_string(),
            "node".to_string()
        )));
    }
}
