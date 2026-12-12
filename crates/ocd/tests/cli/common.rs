//! Shared fixtures for the command-line tests.

use assert_cmd::Command;
use assert_fs::TempDir;
use assert_fs::prelude::*;

/// `ocd` with `dir` as its working directory, so that printed paths stay relative.
pub fn ocd(dir: &TempDir) -> Command {
    let mut command = Command::cargo_bin("ocd").unwrap();
    command.current_dir(dir.path());
    command
}

/// A temporary directory holding the given empty files. Parent directories are created.
pub fn tree(files: &[&str]) -> TempDir {
    let dir = TempDir::new().unwrap();
    for file in files {
        dir.child(file).touch().unwrap();
    }
    dir
}

/// Sorted paths of everything below `dir`, relative to it. Directories end in `/`.
pub fn listing(dir: &TempDir) -> Vec<String> {
    let mut names = Vec::new();
    collect(dir.path(), dir.path(), &mut names);
    names.sort();
    names
}

fn collect(root: &std::path::Path, dir: &std::path::Path, names: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path
            .strip_prefix(root)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        if path.is_dir() {
            names.push(format!("{name}/"));
            collect(root, &path, names);
        } else {
            names.push(name);
        }
    }
}
