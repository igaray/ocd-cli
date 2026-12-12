//! Filesystem helpers shared by the subcommands.

use anyhow::Context;
use anyhow::Result;
use anyhow::anyhow;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

/// Returns true if the directory entry begins with a period.
pub fn is_hidden(entry: &Path) -> bool {
    entry
        .file_name()
        .and_then(|s| s.to_str())
        .is_some_and(|s| (s != "." || s != "./") && s.starts_with('.'))
}

/// Given a path, creates a directory.
pub fn create_directory(directory: &Path) -> Result<()> {
    match std::fs::create_dir(directory) {
        Err(reason) if reason.kind() != io::ErrorKind::AlreadyExists => Err(reason)
            .with_context(|| format!("failed to create directory {}", directory.display())),
        _ => Ok(()),
    }
}

/// Given source and destination paths, will move the source to the destination.
pub fn move_file(src: &Path, dir: &Path) -> Result<()> {
    let dst = dir.join(file_name(src)?);
    std::fs::rename(src, &dst)
        .with_context(|| format!("failed to move {} to {}", src.display(), dst.display()))
}

/// Replaces the file stem of `path` with `filename` and keeps the extension.
pub fn rename_file(path: &mut PathBuf, filename: String) {
    let extension = path.extension().map_or_default(OsStr::to_os_string);
    path.set_file_name(filename);
    path.set_extension(extension);
}

/// Writes the undo script to `undo.sh` in the working directory.
pub fn write_undo_script(script: &str) -> Result<()> {
    fs::write("undo.sh", script).context("failed to write undo.sh")
}

/// The last component of `path`. Paths such as `/` and `..` have none.
pub fn file_name(path: &Path) -> Result<&OsStr> {
    path.file_name()
        .ok_or_else(|| anyhow!("{} has no file name", path.display()))
}

pub fn fs_rename_file(use_git: bool, src: &PathBuf, dst: &PathBuf) -> Result<()> {
    if use_git {
        let _output = Command::new("git")
            .arg("mv")
            .args([src, dst])
            .output()
            .context("failed to run `git mv`; install git and ensure it is on PATH")?;
        // TODO: do something with the output
    } else {
        fs::rename(src, dst)
            .with_context(|| format!("failed to rename {} to {}", src.display(), dst.display()))?;
    }
    Ok(())
}
