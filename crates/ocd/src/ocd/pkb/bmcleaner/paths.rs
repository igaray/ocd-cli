//! Checks that the input, output and log paths are three distinct, writable
//! files, and creates the temporary files that are later published to them.

use std::fs::File;
use std::io;
use std::path::Path;
use std::path::PathBuf;
use tempfile::NamedTempFile;

pub(super) fn validate_distinct_paths(input: &Path, output: &Path, log: &Path) -> io::Result<()> {
    if paths_alias(input, output)? {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "input and output paths must be distinct",
        ));
    }
    if paths_alias(input, log)? {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "input and log paths must be distinct",
        ));
    }
    if paths_alias(output, log)? {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "output and log paths must be distinct",
        ));
    }
    Ok(())
}

fn paths_alias(first: &Path, second: &Path) -> io::Result<bool> {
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
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path must name a file"))?;
    let second_name = second
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path must name a file"))?;
    if first_name == second_name {
        return Ok(true);
    }
    probe_sibling_aliases(&first_parent, first_name, second_name)
}

fn canonical_parent(path: &Path) -> io::Result<PathBuf> {
    path.parent()
        .unwrap_or_else(|| Path::new("."))
        .canonicalize()
}

fn canonical_if_existing(path: &Path) -> io::Result<Option<PathBuf>> {
    match path.canonicalize() {
        Ok(path) => Ok(Some(path)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn probe_sibling_aliases(
    parent: &Path,
    first_name: &std::ffi::OsStr,
    second_name: &std::ffi::OsStr,
) -> io::Result<bool> {
    let probe = tempfile::tempdir_in(parent).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("unable to create filesystem alias probe in {parent:?}: {error}"),
        )
    })?;
    File::options()
        .write(true)
        .create_new(true)
        .open(probe.path().join(first_name))
        .map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("unable to probe filesystem alias for {first_name:?}: {error}"),
            )
        })?;
    match File::options()
        .write(true)
        .create_new(true)
        .open(probe.path().join(second_name))
    {
        Ok(_) => Ok(false),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(true),
        Err(error) => Err(io::Error::new(
            error.kind(),
            format!("unable to probe filesystem alias for {second_name:?}: {error}"),
        )),
    }
}

pub(super) fn temporary_file_for(path: &Path) -> io::Result<NamedTempFile> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let temporary = NamedTempFile::new_in(parent)?;
    if let Ok(metadata) = path.metadata() {
        temporary
            .as_file()
            .set_permissions(metadata.permissions())?;
    }
    Ok(temporary)
}

pub(super) fn validate_destination(path: &Path) -> io::Result<()> {
    match path.symlink_metadata() {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "destination must not be a symbolic link: {}",
                path.display()
            ),
        )),
        Ok(metadata) if !metadata.is_file() => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("destination must be a regular file: {}", path.display()),
        )),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}
