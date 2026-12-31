//! Initial collection order. Build sibling lists including unselected parents
//! so a glob or files-only walk still keeps each subtree together.
mod natural;

use super::options::Mode;
use anyhow::{Context, Result};
use chrono::{DateTime, Local, NaiveDate, NaiveDateTime};
use clap::{Args, ValueEnum};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub(super) enum SortBy {
    #[default]
    Extension,
    Name,
    Path,
    Size,
    Modified,
    Created,
}

#[derive(Args, Clone, Debug, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent CLI sort modifiers"
)]
pub struct SortOptions {
    /// Sort siblings before planning. Created uses TSS dates for images.
    #[arg(long, value_enum, default_value_t)]
    pub(super) sort: SortBy,
    /// Reverse sibling order, keeping parents first and missing dates last.
    #[arg(long)]
    pub(super) reverse: bool,
    /// Mix directories and files instead of grouping directories first.
    #[arg(long)]
    pub(super) mix_dirs: bool,
    /// Compare digits as text rather than numeric runs.
    #[arg(long)]
    pub(super) lexical: bool,
    /// Preserve case when comparing names and extensions.
    #[arg(long)]
    pub(super) case_sensitive: bool,
}

impl SortOptions {
    pub(super) fn label(&self) -> String {
        let name = match self.sort {
            SortBy::Extension => "EXT",
            SortBy::Name => "NAME",
            SortBy::Path => "PATH",
            SortBy::Size => "SIZE",
            SortBy::Created => "CREATE",
            SortBy::Modified => "MOD",
        };
        format!("{name} {}", if self.reverse { '↓' } else { '↑' })
    }
}

struct Entry {
    path: PathBuf,
    directory: bool,
    name: String,
    extension: String,
    size: u64,
    time: Option<NaiveDateTime>,
}

impl SortOptions {
    fn text(&self, value: &OsStr) -> String {
        let text = value.to_string_lossy();
        if self.case_sensitive {
            text.into_owned()
        } else {
            text.to_lowercase()
        }
    }

    fn compare_text(&self, a: &str, b: &str) -> Ordering {
        if self.lexical {
            a.cmp(b)
        } else {
            natural::compare(a, b)
        }
    }

    fn compare(&self, a: &Entry, b: &Entry) -> Ordering {
        let group = (b.directory && !self.mix_dirs).cmp(&(a.directory && !self.mix_dirs));
        let available = b.time.is_some().cmp(&a.time.is_some());
        let key = match self.sort {
            SortBy::Extension => self.compare_text(&a.extension, &b.extension),
            SortBy::Size => a.size.cmp(&b.size),
            SortBy::Modified | SortBy::Created => a.time.cmp(&b.time),
            // Paths are compared component by component in the tree.
            SortBy::Name | SortBy::Path => Ordering::Equal,
        };
        let order = key
            .then_with(|| self.compare_text(&a.name, &b.name))
            .then_with(|| a.path.cmp(&b.path));
        group
            .then(available)
            .then(if self.reverse { order.reverse() } else { order })
    }

    fn entry(
        &self,
        path: PathBuf,
        kind: Mode,
        image_date: &mut impl FnMut(&Path) -> Result<Option<NaiveDate>>,
        extensions: &[impl AsRef<OsStr>],
    ) -> Result<Entry> {
        // Discovery already established the type except in mixed mode. In
        // particular, normal files-only name sorts need no extra stat calls.
        let inspect = || {
            path.symlink_metadata()
                .with_context(|| format!("failed to inspect {}", path.display()))
        };
        let metadata =
            if matches!(kind, Mode::All) || matches!(self.sort, SortBy::Size | SortBy::Modified) {
                Some(inspect()?)
            } else {
                None
            };
        let directory = match kind {
            Mode::All => metadata.as_ref().is_some_and(std::fs::Metadata::is_dir),
            Mode::Directories => true,
            Mode::Files => false,
        };
        let time = match self.sort {
            SortBy::Modified => metadata
                .as_ref()
                .and_then(|m| m.modified().ok())
                .map(|t| DateTime::<chrono::Utc>::from(t).naive_utc()),
            SortBy::Created
                if !directory && super::selection::matches_extension(&path, extensions) =>
            {
                image_date(&path)?.map(|d| d.and_time(chrono::NaiveTime::MIN))
            }
            SortBy::Created => {
                let metadata = match metadata.as_ref() {
                    Some(m) => m,
                    None => &inspect()?,
                };
                metadata
                    .created()
                    .ok()
                    .map(|t| DateTime::<Local>::from(t).naive_local())
            }
            _ => None,
        };
        let extension = if directory {
            String::new()
        } else {
            self.text(path.extension().unwrap_or_default())
        };
        Ok(Entry {
            name: self.text(path.file_name().unwrap_or_default()),
            extension,
            path,
            directory,
            size: metadata.map_or(0, |m| m.len()),
            time,
        })
    }

    /// Prepare keys once; comparison performs no filesystem access.
    pub fn ordered(
        &self,
        files: &[PathBuf],
        mode: Mode,
        extensions: &[impl AsRef<OsStr>],
        mut image_date: impl FnMut(&Path) -> Result<Option<NaiveDate>>,
    ) -> Result<Vec<PathBuf>> {
        let selected: HashSet<_> = files.iter().map(PathBuf::as_path).collect();
        let mut seen = HashSet::new();
        let mut children: HashMap<PathBuf, Vec<Entry>> = HashMap::new();
        let mut pending = Vec::new();
        for path in files.iter().flat_map(|file| file.ancestors()) {
            if !seen.insert(path) {
                continue;
            }
            let Some(parent) = path.parent() else {
                pending.push(path.to_owned());
                continue;
            };
            let kind = if selected.contains(path) {
                mode
            } else {
                Mode::Directories
            };
            children
                .entry(parent.to_owned())
                .or_default()
                .push(self.entry(path.to_owned(), kind, &mut image_date, extensions)?);
        }
        let mut ordered = Vec::with_capacity(selected.len());
        while let Some(path) = pending.pop() {
            if let Some(mut siblings) = children.remove(&path) {
                siblings.sort_unstable_by(|a, b| self.compare(a, b));
                pending.extend(siblings.into_iter().rev().map(|entry| entry.path));
            }
            if selected.contains(path.as_path()) {
                ordered.push(path);
            }
        }
        Ok(ordered)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtree_order_survives_reversal_filtering_and_duplicate_inputs() {
        let root = tempfile::tempdir().unwrap();
        let paths = |names: &[&str]| {
            names
                .iter()
                .map(|name| root.path().join(name))
                .collect::<Vec<_>>()
        };
        for name in ["dir2", "dir10", "dir2/child"] {
            std::fs::create_dir(root.path().join(name)).unwrap();
        }
        for name in ["a", "dir2/z", "dir2/child/x", "dir10/b"] {
            std::fs::write(root.path().join(name), "").unwrap();
        }
        let files = paths(&[
            "a",
            "dir2/z",
            "dir10/b",
            "dir2",
            "dir2/child/x",
            "dir2/child",
            "dir2/z",
        ]);
        for (reverse, mix_dirs, expected) in [
            (
                false,
                false,
                [
                    "dir2",
                    "dir2/child",
                    "dir2/child/x",
                    "dir2/z",
                    "dir10/b",
                    "a",
                ],
            ),
            (
                true,
                false,
                [
                    "dir10/b",
                    "dir2",
                    "dir2/child",
                    "dir2/child/x",
                    "dir2/z",
                    "a",
                ],
            ),
            (
                false,
                true,
                [
                    "a",
                    "dir2",
                    "dir2/child",
                    "dir2/child/x",
                    "dir2/z",
                    "dir10/b",
                ],
            ),
            (
                true,
                true,
                [
                    "dir10/b",
                    "dir2",
                    "dir2/z",
                    "dir2/child",
                    "dir2/child/x",
                    "a",
                ],
            ),
        ] {
            let sort = SortOptions {
                sort: SortBy::Path,
                reverse,
                mix_dirs,
                ..SortOptions::default()
            };
            assert_eq!(
                sort.ordered(&files, Mode::All, &["jpg"], |_| anyhow::bail!(
                    "unexpected date lookup"
                ))
                .unwrap(),
                paths(&expected)
            );
        }
    }

    #[test]
    fn missing_dates_always_sort_last_and_duplicates_only_request_one_lookup() {
        let root = tempfile::tempdir().unwrap();
        let a = root.path().join("a.jpg");
        let b = root.path().join("b.JPG");
        for file in [&a, &b] {
            std::fs::write(file, "").unwrap();
        }
        for reverse in [true, false] {
            let sort = SortOptions {
                sort: SortBy::Created,
                reverse,
                ..SortOptions::default()
            };
            let mut calls = Vec::new();
            let result = sort
                .ordered(
                    &[a.clone(), b.clone(), a.clone()],
                    Mode::Files,
                    &["jpg"],
                    |path| {
                        calls.push(path.to_owned());
                        Ok((path == b).then_some(NaiveDate::MIN))
                    },
                )
                .unwrap();
            assert_eq!(result, [b.clone(), a.clone()]);
            assert_eq!(calls, [a.clone(), b.clone()]);
        }
    }
}
