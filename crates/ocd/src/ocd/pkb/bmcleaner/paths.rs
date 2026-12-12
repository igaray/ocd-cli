//! Checks that the input, output and log paths are three distinct, writable
//! files, and creates the temporary files that are later published to them.

use anyhow::Context;
use anyhow::Result;
use anyhow::anyhow;
use anyhow::bail;
use std::fs::File;
use std::io;
use std::path::Path;
use std::path::PathBuf;
use tempfile::NamedTempFile;

pub(super) fn validate_distinct_paths(input: &Path, output: &Path, log: &Path) -> Result<()> {
    if paths_alias(input, output)? {
        bail!("input and output paths must be distinct");
    }
    if paths_alias(input, log)? {
        bail!("input and log paths must be distinct");
    }
    if paths_alias(output, log)? {
        bail!("output and log paths must be distinct");
    }
    Ok(())
}

fn paths_alias(first: &Path, second: &Path) -> Result<bool> {
    if first == second {
        return Ok(true);
    }

    let first_canonical = canonical_if_existing(first)?;
    let second_canonical = canonical_if_existing(second)?;
    match (first_canonical, second_canonical) {
        (Some(first), Some(second)) => return Ok(first == second),
        (Some(_), None) | (None, Some(_)) => return Ok(false),
        (None, None) => {}
    }

    let first_parent = canonical_parent(first)?;
    let second_parent = canonical_parent(second)?;
    if first_parent != second_parent {
        return Ok(false);
    }
    let first_name = first
        .file_name()
        .ok_or_else(|| anyhow!("path must name a file: {}", first.display()))?;
    let second_name = second
        .file_name()
        .ok_or_else(|| anyhow!("path must name a file: {}", second.display()))?;
    if first_name == second_name {
        return Ok(true);
    }
    probe_sibling_aliases(&first_parent, first_name, second_name)
}

/// The directory that holds `path`. A bare file name such as `output.md` has
/// the empty path as its parent, which means the working directory.
fn parent_directory(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

fn canonical_parent(path: &Path) -> Result<PathBuf> {
    let parent = parent_directory(path);
    parent
        .canonicalize()
        .with_context(|| format!("failed to resolve directory {}", parent.display()))
}

fn canonical_if_existing(path: &Path) -> Result<Option<PathBuf>> {
    match path.canonicalize() {
        Ok(path) => Ok(Some(path)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("failed to resolve {}", path.display())),
    }
}

fn probe_sibling_aliases(
    parent: &Path,
    first_name: &std::ffi::OsStr,
    second_name: &std::ffi::OsStr,
) -> Result<bool> {
    let probe = tempfile::tempdir_in(parent).with_context(|| {
        format!(
            "unable to create filesystem alias probe in {}",
            parent.display()
        )
    })?;
    File::options()
        .write(true)
        .create_new(true)
        .open(probe.path().join(first_name))
        .with_context(|| {
            format!(
                "unable to probe filesystem alias for {}",
                first_name.display()
            )
        })?;
    match File::options()
        .write(true)
        .create_new(true)
        .open(probe.path().join(second_name))
    {
        Ok(_) => Ok(false),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(true),
        Err(error) => Err(error).with_context(|| {
            format!(
                "unable to probe filesystem alias for {}",
                second_name.display()
            )
        }),
    }
}

pub(super) fn temporary_file_for(path: &Path) -> Result<NamedTempFile> {
    let failed = || format!("failed to create temporary file for {}", path.display());
    let parent = parent_directory(path);
    let temporary = NamedTempFile::new_in(parent).with_context(failed)?;
    if let Ok(metadata) = path.metadata() {
        temporary
            .as_file()
            .set_permissions(metadata.permissions())
            .with_context(failed)?;
    }
    Ok(temporary)
}

pub(super) fn validate_destination(path: &Path) -> Result<()> {
    match path.symlink_metadata() {
        Ok(metadata) if metadata.file_type().is_symlink() => bail!(
            "destination must not be a symbolic link: {}",
            path.display()
        ),
        Ok(metadata) if !metadata.is_file() => {
            bail!("destination must be a regular file: {}", path.display())
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).with_context(|| format!("failed to inspect {}", path.display())),
    }
}
