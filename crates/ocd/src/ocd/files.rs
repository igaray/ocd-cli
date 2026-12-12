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

/// Moves `src` to the complete path `dst`, with `git mv` when `use_git` is set.
/// A `git mv` that fails is an error that carries what git printed.
pub fn move_path(use_git: bool, src: &Path, dst: &Path) -> Result<()> {
    let failed = || format!("failed to move {} to {}", src.display(), dst.display());
    if !use_git {
        return fs::rename(src, dst).with_context(failed);
    }
    let output = Command::new("git")
        .arg("mv")
        .args([src, dst])
        .output()
        .context("failed to run `git mv`; install git and ensure it is on PATH")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!(
            "`git mv` failed ({}): {}",
            output.status,
            stderr.trim()
        ))
        .with_context(failed);
    }
    Ok(())
}
