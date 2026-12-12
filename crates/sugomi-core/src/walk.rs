//! The files of a project: everything under a folder but `node_modules` and what its ignore
//! files leave out. The repository is walked once, and the packages, plugins and sources all
//! come from that one list.

use std::path::{Path, PathBuf};

/// Every file under `root` (a link to one too), sorted.
pub fn files(root: &Path) -> Vec<PathBuf> {
    let walker = ignore::WalkBuilder::new(root)
        .require_git(false)
        .filter_entry(|entry| entry.file_name() != "node_modules")
        .build();
    let mut found: Vec<PathBuf> = walker
        .flatten()
        .filter(|entry| {
            entry
                .file_type()
                .is_some_and(|kind| kind.is_file() || (kind.is_symlink() && entry.path().is_file()))
        })
        .map(|entry| entry.into_path())
        .collect();
    found.sort_unstable();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_but_node_modules_hidden_and_ignored_ones_sorted() {
        let dir = tempfile::tempdir().unwrap();
        for file in [
            "b.js",
            "a/c.js",
            "node_modules/x/index.js",
            "dist/out.js",
            ".gitignore",
        ] {
            let path = dir.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "dist\n").unwrap();
        }
        let found: Vec<String> = files(dir.path())
            .iter()
            .map(|path| {
                let relative = path.strip_prefix(dir.path()).unwrap();
                relative.to_string_lossy().replace('\\', "/")
            })
            .collect();
        assert_eq!(found, ["a/c.js", "b.js"], "hidden files are left out too");
    }
}
