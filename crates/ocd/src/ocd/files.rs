//! Filesystem helpers shared by the subcommands.

use anyhow::Context;
use anyhow::Result;
use anyhow::anyhow;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::io::Write;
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

/// Creates `directory`. Returns whether it was created: `false` means it
/// already existed.
pub fn create_directory(directory: &Path) -> Result<bool> {
    match std::fs::create_dir(directory) {
        Ok(()) => Ok(true),
        Err(reason) if reason.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        Err(reason) => Err(reason)
            .with_context(|| format!("failed to create directory {}", directory.display())),
    }
}

/// Replaces the file stem of `path` with `filename` and keeps the extension.
pub fn rename_file(path: &mut PathBuf, filename: String) {
    let extension = path.extension().map_or_default(OsStr::to_os_string);
    path.set_file_name(filename);
    path.set_extension(extension);
}

/// The undo script, in the working directory.
pub const UNDO_SCRIPT: &str = "undo.sh";

/// Writes the undo script. It is written to a temporary file first and then
/// put in place, so a script is either complete or absent, and an existing
/// one is never replaced.
pub fn write_undo_script(script: &str) -> Result<()> {
    let failed = || format!("failed to write {UNDO_SCRIPT}");
    let mut file = tempfile::NamedTempFile::new_in(".").with_context(failed)?;
    file.write_all(script.as_bytes()).with_context(failed)?;
    file.persist_noclobber(UNDO_SCRIPT).with_context(failed)?;
    Ok(())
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
