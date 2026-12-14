//! A file name as text, split into stem and extension.
//!
//! The instructions of a program change a [`Name`], never a path. The path is
//! built once, when the whole program has run, so text that an instruction
//! puts into the stem is never read as an extension or as a directory.

use anyhow::Result;
use anyhow::anyhow;
use anyhow::bail;
use std::ffi::OsStr;
use std::path::Path;
use std::path::PathBuf;

/// The stem and extension of one file name.
///
/// The split is the one of [`Path::file_stem`] and [`Path::extension`]: the
/// extension is the text after the last period, and a name that only starts
/// with a period, such as `.bashrc`, has none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Name {
    /// The name without its extension. Instructions change this.
    pub stem: String,
    /// The extension without its period. `None` means no extension and no
    /// period; `Some("")` is a name that ends with a period.
    pub extension: Option<String>,
}

impl Name {
    /// The name of the file at `path`. It must be valid UTF-8.
    pub fn of(path: &Path) -> Result<Self> {
        let text = |part: &OsStr| {
            part.to_str()
                .map(str::to_string)
                .ok_or_else(|| anyhow!("the name of {} is not valid UTF-8", path.display()))
        };
        let stem = path
            .file_stem()
            .ok_or_else(|| anyhow!("{} has no file name", path.display()))?;
        Ok(Self {
            stem: text(stem)?,
            extension: path.extension().map(text).transpose()?,
        })
    }

    /// Replaces the extension. An empty `extension` removes it.
    pub fn set_extension(&mut self, extension: &str) {
        self.extension = (!extension.is_empty()).then(|| extension.to_string());
    }

    /// The complete file name: the stem, then a period and the extension if
    /// there is one.
    pub fn file_name(&self) -> String {
        self.extension.as_ref().map_or_else(
            || self.stem.clone(),
            |extension| format!("{}.{extension}", self.stem),
        )
    }

    /// `path` with its file name replaced by this one.
    ///
    /// The file must stay in its directory under a plain name: an empty stem,
    /// `.`, `..` or a name with a path separator is an error, so no rule text
    /// can move a file somewhere else.
    pub fn replace_in(&self, path: &Path) -> Result<PathBuf> {
        let name = self.file_name();
        if self.stem.is_empty() {
            bail!("{}: the new name `{name}` has no stem", path.display());
        }
        let renamed = path.with_file_name(&name);
        let plain = !name.chars().any(std::path::is_separator)
            && renamed.file_name() == Some(OsStr::new(&name))
            && renamed.parent() == path.parent();
        if !plain {
            bail!("{}: `{name}` is not a plain file name", path.display());
        }
        Ok(renamed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(stem: &str, extension: Option<&str>) -> Name {
        Name {
            stem: stem.to_string(),
            extension: extension.map(str::to_string),
        }
    }

    #[test]
    fn a_name_splits_at_its_last_period() {
        let of = |path: &str| Name::of(Path::new(path)).unwrap();
        assert_eq!(of("dir/a.txt"), name("a", Some("txt")));
        assert_eq!(of("a.tar.gz"), name("a.tar", Some("gz")));
        assert_eq!(of("README"), name("README", None));
        assert_eq!(of(".bashrc"), name(".bashrc", None));
        assert_eq!(of("a."), name("a", Some("")));
    }

    #[test]
    fn a_name_is_put_back_together_unchanged() {
        for file_name in ["a.txt", "a.tar.gz", "README", ".bashrc", "a.", "a b.c d"] {
            let path = Path::new("dir").join(file_name);
            let name = Name::of(&path).unwrap();
            assert_eq!(name.file_name(), file_name);
            assert_eq!(name.replace_in(&path).unwrap(), path);
        }
    }

    #[test]
    fn a_path_without_a_file_name_has_no_name() {
        assert!(Name::of(Path::new("..")).is_err());
        assert!(Name::of(Path::new("/")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_name_that_is_not_utf8_is_an_error() {
        use std::os::unix::ffi::OsStrExt;
        for bytes in [&b"bad\xff.txt"[..], &b"good.b\xffd"[..]] {
            let error = Name::of(Path::new(OsStr::from_bytes(bytes))).unwrap_err();
            assert!(error.to_string().ends_with(" is not valid UTF-8"));
        }
    }

    /// Periods in the stem stay in the stem (issue #33).
    #[test]
    fn periods_in_the_stem_are_not_an_extension() {
        let path = Path::new("dir/old.txt");
        let renamed = |stem, extension| name(stem, extension).replace_in(path).unwrap();
        assert_eq!(renamed("a.b", Some("txt")), Path::new("dir/a.b.txt"));
        assert_eq!(renamed("a.b", None), Path::new("dir/a.b"));
        assert_eq!(renamed("..", Some("txt")), Path::new("dir/...txt"));
    }

    #[test]
    fn set_extension_replaces_or_removes() {
        let mut changed = name("a.b", Some("txt"));
        changed.set_extension("tar.gz");
        assert_eq!(changed.file_name(), "a.b.tar.gz");
        changed.set_extension("");
        assert_eq!(changed, name("a.b", None));
    }

    #[test]
    fn a_name_that_would_leave_the_directory_is_refused() {
        let path = Path::new("dir/old.txt");
        let refused = |stem, extension| {
            name(stem, extension)
                .replace_in(path)
                .unwrap_err()
                .to_string()
        };
        for (stem, extension) in [
            ("a/b", Some("txt")),
            ("../a", Some("txt")),
            ("/tmp/a", None),
            ("a", Some("x/y")),
            (".", None),
            ("..", None),
        ] {
            let error = refused(stem, extension);
            assert!(error.starts_with("dir/old.txt: `"), "{error}");
            assert!(error.ends_with("` is not a plain file name"), "{error}");
        }
        assert_eq!(
            refused("", Some("txt")),
            "dir/old.txt: the new name `.txt` has no stem"
        );
    }
}
