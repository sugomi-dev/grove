//! Which files are sources: JavaScript and TypeScript, in CommonJS, ESM or either, but not the
//! TypeScript declaration files.

use std::path::Path;

/// The extensions of the source files.
pub const EXTENSIONS: &[&str] = &["js", "cjs", "mjs", "jsx", "ts", "cts", "mts", "tsx"];

/// A TypeScript declaration file: it only declares types, so it is not part of the graph.
pub fn is_declaration(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    [".d.ts", ".d.cts", ".d.mts"]
        .iter()
        .any(|suffix| name.ends_with(suffix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declaration_files_are_told_apart_by_their_whole_suffix() {
        for declaration in ["types.d.ts", "lib/types.d.cts", "types.d.mts"] {
            assert!(is_declaration(Path::new(declaration)), "{declaration}");
        }
        for source in ["index.ts", "d.ts", "lib/types.d.js", "types.mts"] {
            assert!(!is_declaration(Path::new(source)), "{source}");
        }
    }
}
