//! Selects the files and directories that `ocd mrn` operates on.

use crate::ocd::mrn::args::MassRenameArgs;
use crate::ocd::options::Mode;
use anyhow::Context;
use anyhow::Result;
use anyhow::anyhow;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use walkdir::WalkDir;

/// Navigating the files to operate on differs depending on the combination of options that filter entries, which are:
/// - whether to recurse the directory tree or not
/// - whether a glob filter must be applied or not
/// - whether operations are to be applies to files, directories, or all
///
/// recurse | glob | mode | case
/// --------|------|------|-----
/// F       | none | f    | 1
/// F       | none | d    | 2
/// F       | none | a    | 3
/// T       | none | f    | 4
/// T       | none | d    | 5
/// T       | none | a    | 6
/// F       | some | f    | 7
/// T       | some | f    | 7
/// F       | some | d    | 8
/// T       | some | d    | 8
/// T       | some | a    | 9
/// F       | some | a    | 9
pub(super) fn entries(config: &MassRenameArgs) -> Result<Vec<PathBuf>> {
    match (&config.glob, config.recurse) {
        (Some(glob_input), _) => glob_entries(&config.dir, glob_input, config.mode),
        (None, false) => dir_entries(&config.dir, config.mode),
        (None, true) => walk_entries(&config.dir, config.mode),
    }
}

/// The file type of an entry, as reported by `std::fs` or by `walkdir`.
trait FileKind {
    fn is_file(&self) -> bool;
    fn is_dir(&self) -> bool;
}

impl FileKind for fs::FileType {
    fn is_file(&self) -> bool {
        fs::FileType::is_file(self)
    }

    fn is_dir(&self) -> bool {
        fs::FileType::is_dir(self)
    }
}

impl FileKind for walkdir::FileType {
    fn is_file(&self) -> bool {
        walkdir::FileType::is_file(self)
    }

    fn is_dir(&self) -> bool {
        walkdir::FileType::is_dir(self)
    }
}

/// Whether `mode` keeps an entry. The file type is looked up only when needed.
fn mode_accepts<K: FileKind>(
    mode: Mode,
    file_type: impl FnOnce() -> std::io::Result<K>,
) -> std::io::Result<bool> {
    Ok(match mode {
        Mode::All => true,
        Mode::Files => file_type()?.is_file(),
        Mode::Directories => file_type()?.is_dir(),
    })
}

/// Cases 1 to 3: the direct children of `dir`.
fn dir_entries(dir: &Path, mode: Mode) -> Result<Vec<PathBuf>> {
    let list_error = || format!("failed to list files in {}", dir.display());
    let mut entries_vec = Vec::new();
    for entry in fs::read_dir(dir).with_context(list_error)? {
        let entry = entry.with_context(list_error)?;
        if mode_accepts(mode, || entry.file_type()).with_context(list_error)? {
            entries_vec.push(entry.path());
        }
    }
    Ok(entries_vec)
}

/// Cases 4 to 6: `dir` itself and everything below it.
fn walk_entries(dir: &Path, mode: Mode) -> Result<Vec<PathBuf>> {
    let mut entries_vec = Vec::new();
    for entry in WalkDir::new(dir) {
        let entry =
            entry.with_context(|| format!("failed to list files below {}", dir.display()))?;
        if mode_accepts(mode, || Ok(entry.file_type()))? {
            entries_vec.push(entry.into_path());
        }
    }
    Ok(entries_vec)
}

/// Cases 7 to 9: the paths matching `dir` joined with the glob pattern.
/// Unreadable matches are skipped.
fn glob_entries(dir: &Path, glob_input: &str, mode: Mode) -> Result<Vec<PathBuf>> {
    let path = dir.join(glob_input);
    let glob_path = path
        .to_str()
        .ok_or_else(|| anyhow!("{} is not valid UTF-8", path.display()))?;
    let matches =
        glob::glob(glob_path).with_context(|| format!("invalid glob pattern `{glob_path}`"))?;
    let mut entries_vec = Vec::new();
    for entry in matches.filter_map(Result::ok) {
        let file_type = || fs::metadata(&entry).map(|metadata| metadata.file_type());
        if mode_accepts(mode, file_type)
            .with_context(|| format!("failed to inspect {}", entry.display()))?
        {
            entries_vec.push(entry);
        }
    }
    Ok(entries_vec)
}

#[cfg(test)]
mod test {
    use super::*;

    fn config(dir: &Path, mode: Mode, recurse: bool, glob: Option<&str>) -> MassRenameArgs {
        MassRenameArgs {
            verbosity: 0,
            silent: true,
            dir: dir.to_path_buf(),
            dry_run: true,
            undo: false,
            yes: true,
            git: false,
            mode,
            recurse,
            input: String::new(),
            glob: glob.map(String::from),
        }
    }

    /// `a.txt`, `b.md`, `sub/c.txt` and the empty directory `sub/deep`.
    fn tree() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("sub/deep")).unwrap();
        for file in ["a.txt", "b.md", "sub/c.txt"] {
            fs::write(root.path().join(file), "").unwrap();
        }
        root
    }

    /// Sorted entry paths relative to `dir`; `dir` itself is the empty string.
    fn listed(dir: &Path, mode: Mode, recurse: bool, glob: Option<&str>) -> Vec<String> {
        let mut names: Vec<String> = entries(&config(dir, mode, recurse, glob))
            .unwrap()
            .iter()
            .map(|path| {
                path.strip_prefix(dir)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .to_string()
            })
            .collect();
        names.sort();
        names
    }

    // The next three tests cover every row of the table documented on `entries`.
    #[test]
    fn entries_of_a_directory() {
        let root = tree();
        let dir = root.path();
        assert_eq!(listed(dir, Mode::Files, false, None), ["a.txt", "b.md"]);
        assert_eq!(listed(dir, Mode::Directories, false, None), ["sub"]);
        let all = listed(dir, Mode::All, false, None);
        assert_eq!(all, ["a.txt", "b.md", "sub"]);
    }

    #[test]
    fn entries_of_a_directory_tree() {
        let root = tree();
        let dir = root.path();
        let files = listed(dir, Mode::Files, true, None);
        assert_eq!(files, ["a.txt", "b.md", "sub/c.txt"]);
        let directories = listed(dir, Mode::Directories, true, None);
        assert_eq!(directories, ["", "sub", "sub/deep"]);
        let all = listed(dir, Mode::All, true, None);
        assert_eq!(all, ["", "a.txt", "b.md", "sub", "sub/c.txt", "sub/deep"]);
    }

    #[test]
    fn entries_matching_a_glob_ignore_recurse() {
        let root = tree();
        let dir = root.path();
        for recurse in [false, true] {
            assert_eq!(listed(dir, Mode::Files, recurse, Some("*.txt")), ["a.txt"]);
            assert_eq!(listed(dir, Mode::Directories, recurse, Some("*")), ["sub"]);
            let all = listed(dir, Mode::All, recurse, Some("*"));
            assert_eq!(all, ["a.txt", "b.md", "sub"]);
        }
    }

    #[test]
    fn entries_report_an_unreadable_directory() {
        let root = tempfile::tempdir().unwrap();
        let missing = root.path().join("missing");
        for recurse in [false, true] {
            for mode in [Mode::Files, Mode::Directories, Mode::All] {
                let error = entries(&config(&missing, mode, recurse, None)).unwrap_err();
                assert!(
                    error.to_string().contains("failed to list files"),
                    "{error}"
                );
            }
        }
    }
}
