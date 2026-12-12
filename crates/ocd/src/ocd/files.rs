//! Filesystem helpers shared by the subcommands.

use std::fs;
use std::io;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

/// Returns true if the directory entry begins with a period.
pub(crate) fn is_hidden(entry: &Path) -> bool {
    entry
        .file_name()
        .and_then(|s| s.to_str())
        .is_some_and(|s| (s != "." || s != "./") && s.starts_with('.'))
}

/// Given a path, creates a directory.
pub(crate) fn create_directory(directory: &Path) -> io::Result<()> {
    let mut full_path = PathBuf::new();
    full_path.push(directory);
    match std::fs::create_dir(&full_path) {
        Ok(_) => Ok(()),
        Err(reason) => match reason.kind() {
            io::ErrorKind::AlreadyExists => Ok(()),
            _ => Err(reason),
        },
    }
}

/// Given source and destination paths, will move the source to the destination.
pub(crate) fn move_file(src: &PathBuf, dir: &PathBuf) -> io::Result<()> {
    let mut dst = PathBuf::new();
    dst.push(dir);
    dst.push(src.file_name().unwrap());
    std::fs::rename(src, dst)?;
    Ok(())
}

pub(crate) fn rename_file(path: &mut PathBuf, filename: String) {
    let extension = match path.extension() {
        None => String::new(),
        Some(extension) => String::from(extension.to_str().unwrap()),
    };
    path.set_file_name(filename);
    path.set_extension(extension);
}

pub(crate) fn fs_rename_file(use_git: bool, src: &PathBuf, dst: &PathBuf) -> io::Result<()> {
    if use_git {
        let src = src.to_str().unwrap();
        let dst = dst.to_str().unwrap();
        let _output = Command::new("git")
            .args(["mv", src, dst])
            .output()
            .expect("Error invoking git.");
        // TODO: do something with the output
    } else {
        fs::rename(src, dst)?
    }
    Ok(())
}
