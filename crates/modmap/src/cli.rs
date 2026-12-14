//! `modmap [<file.md>...] [--check [--github]]`, `modmap --print [<folder>] [options]`,
//! `modmap --help` and `modmap --version`.

use std::io::Write;
use std::path::Path;

pub const USAGE: &str = "usage: modmap [<file.md>...] [--check [--github]] | modmap --print \
[<folder>] [--depth <n>] [--files] [--include <glob>] [--exclude <glob>] [--packages] [--tests] \
| modmap --help | modmap --version";

/// Runs modmap in `root` with `args`; its exit code: 0 when the diagrams are drawn or up to
/// date, 1 when `--check` finds one stale, 2 on an error.
pub fn run(_args: &[String], _root: &Path, _out: &mut impl Write, _err: &mut impl Write) -> u8 {
    2
}
