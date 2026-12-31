//! Select source entries before collection ordering or interpretation.
use crate::ocd::options::Mode;
use anyhow::{Context, Result, anyhow};
use std::ffi::OsStr;
use std::fs;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Accept one final extension, with or without its leading dot.
pub fn parse_extension(value: &str) -> Result<String, String> {
    let ext = value.strip_prefix('.').unwrap_or(value);
    if ext.is_empty() || ext.contains(['.', '/', '\\']) {
        return Err("expected a single extension such as jpg or .jpg".to_string());
    }
    Ok(ext.to_string())
}

/// Match the entire final extension, ignoring ASCII case.
pub fn matches_extension(entry: &Path, extensions: &[impl AsRef<OsStr>]) -> bool {
    entry.extension().is_some_and(|ext| {
        extensions
            .iter()
            .any(|candidate| ext.eq_ignore_ascii_case(candidate.as_ref()))
    })
}

/// Shared root and traversal limits. The root itself is never selected.
#[derive(Clone, Debug, PartialEq, Eq, clap::Args)]
pub struct Traversal {
    /// Run inside this directory, including an explicitly selected hidden root.
    #[arg(short = 'd', long, default_value = "./")]
    pub dir: PathBuf,

    /// Recurse into subdirectories without a depth limit.
    #[arg(short = 'r', long)]
    pub(super) recurse: bool,

    /// Limit traversal to N levels below the root (1 = immediate children).
    #[arg(long, value_name = "N", conflicts_with = "recurse")]
    pub(super) max_depth: Option<NonZeroUsize>,
}

impl Traversal {
    fn depth(&self) -> usize {
        if self.recurse {
            usize::MAX
        } else {
            self.max_depth.map_or(1, NonZeroUsize::get)
        }
    }
}

/// Selection policies differ between the commands. A positional glob uses the
/// glob crate's own traversal; it has always superseded MRN recursion.
pub struct Selection<'a> {
    pub mode: Mode,
    pub glob: Option<&'a str>,
    pub extensions: &'a [String],
    pub skip_hidden: bool,
    pub follow_file_links: bool,
}

impl Selection<'_> {
    pub fn entries(&self, traversal: &Traversal) -> Result<Vec<PathBuf>> {
        let dir = &traversal.dir;
        if let Some(pattern) = self.glob {
            return self.glob_entries(dir, pattern);
        }
        if dir.is_file() {
            anyhow::bail!("failed to list files in {}: not a directory", dir.display());
        }
        let walker = WalkDir::new(dir)
            .min_depth(1)
            .max_depth(traversal.depth())
            // Creation sorting may resolve dates (or fail) before final ordering.
            .sort_by_file_name()
            .into_iter()
            .filter_entry(|entry| !self.skip_hidden || !crate::ocd::files::is_hidden(entry.path()));
        let mut files = Vec::new();
        for entry in walker {
            let entry =
                entry.with_context(|| format!("failed to list files in {}", dir.display()))?;
            if !self.accepts_extension(entry.path()) {
                continue;
            }
            let kind = entry.file_type();
            let selected = match self.mode {
                Mode::Files => {
                    kind.is_file()
                        || (self.follow_file_links && kind.is_symlink() && entry.path().is_file())
                }
                Mode::Directories => kind.is_dir(),
                Mode::All => true,
            };
            if selected {
                files.push(entry.into_path());
            }
        }
        Ok(files)
    }

    fn accepts_extension(&self, path: &Path) -> bool {
        self.extensions.is_empty() || matches_extension(path, self.extensions)
    }

    fn glob_entries(&self, dir: &Path, pattern: &str) -> Result<Vec<PathBuf>> {
        let path = dir.join(pattern);
        let glob_path = path
            .to_str()
            .ok_or_else(|| anyhow!("{} is not valid UTF-8", path.display()))?;
        let matches =
            glob::glob(glob_path).with_context(|| format!("invalid glob pattern `{glob_path}`"))?;
        let mut files = Vec::new();
        for entry in matches.filter_map(Result::ok) {
            if !self.accepts_extension(&entry) {
                continue;
            }
            let metadata = || {
                fs::metadata(&entry)
                    .with_context(|| format!("failed to inspect {}", entry.display()))
            };
            let selected = match self.mode {
                Mode::All => true,
                Mode::Files => metadata()?.is_file(),
                Mode::Directories => metadata()?.is_dir(),
            };
            if selected {
                files.push(entry);
            }
        }
        Ok(files)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::ocd::date::IMAGE_EXTENSIONS;

    fn entries(dir: &Path, glob: Option<&str>, mode: Mode, recurse: bool) -> Result<Vec<PathBuf>> {
        Selection {
            mode,
            glob,
            extensions: &[],
            skip_hidden: false,
            follow_file_links: false,
        }
        .entries(&Traversal {
            dir: dir.to_owned(),
            recurse,
            max_depth: None,
        })
    }

    #[test]
    fn image_extensions_are_recognized() {
        for name in ["a.jpg", "a.jpeg", "a.tif", "a.tiff", "a.webp", "a.png"] {
            assert!(
                matches_extension(Path::new(name), &IMAGE_EXTENSIONS),
                "{name}"
            );
        }
        for name in ["a.txt", "a.gif", "jpg", "a.jpg.txt", "a"] {
            assert!(
                !matches_extension(Path::new(name), &IMAGE_EXTENSIONS),
                "{name}"
            );
        }
    }

    #[test]
    fn image_extensions_match_exactly_ignoring_ascii_case() {
        for name in ["a.JPG", "a.Jpeg", "a.TIF", "a.TiFf", "a.WebP", "a.PNG"] {
            assert!(
                matches_extension(Path::new(name), &IMAGE_EXTENSIONS),
                "{name}"
            );
        }
        for name in ["a.xjpg", "a.fakepng", "a.jpg.bak", "a.", ".jpg"] {
            assert!(
                !matches_extension(Path::new(name), &IMAGE_EXTENSIONS),
                "{name}"
            );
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

    /// Sorted entry paths relative to `dir`.
    fn listed(dir: &Path, mode: Mode, recurse: bool, glob: Option<&str>) -> Vec<String> {
        let mut names: Vec<String> = entries(dir, glob, mode, recurse)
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
        assert_eq!(directories, ["sub", "sub/deep"]);
        let all = listed(dir, Mode::All, true, None);
        assert_eq!(all, ["a.txt", "b.md", "sub", "sub/c.txt", "sub/deep"]);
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
                let error = entries(&missing, None, mode, recurse).unwrap_err();
                assert!(
                    error.to_string().contains("failed to list files"),
                    "{error}"
                );
            }
        }
    }
}
