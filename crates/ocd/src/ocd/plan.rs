//! A [`Plan`] maps each source path to the [`PlannedChange`] to perform on it. Commands
//! build a plan, present it and execute it; the [`Journal`] of an execution
//! gives the undo script.
//! Only [`Plan::execute`] touches the filesystem.

use crate::ocd::date::DateSource;
use crate::ocd::files::create_directory;
use crate::ocd::files::move_path;
use crate::ocd::journal::Journal;
use anyhow::Result;
use indexmap::IndexMap;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;

/// Always a complete path, including the final filename.
#[derive(Clone, Debug)]
pub struct PlannedChange {
    pub destination: PathBuf,
    pub date_source: Option<DateSource>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Rename,
    Move,
    MoveAndRename,
}

impl PlannedChange {
    pub fn kind(&self, source: &Path) -> ChangeKind {
        if source.parent() == self.destination.parent() {
            ChangeKind::Rename
        } else if source.file_name() == self.destination.file_name() {
            ChangeKind::Move
        } else {
            ChangeKind::MoveAndRename
        }
    }

    pub fn required_directory(&self, source: &Path) -> Option<&Path> {
        self.destination
            .parent()
            .filter(|dir| Some(*dir) != source.parent())
    }
}

/// Preserve insertion order for preview and execution.
#[derive(Debug)]
pub struct Plan {
    // Share immutable destinations with background highlighting without copying paths.
    pub(crate) changes: Arc<IndexMap<PathBuf, PlannedChange>>,
    use_git: bool,
}

impl Plan {
    pub(crate) fn new() -> Self {
        Self {
            changes: Arc::new(IndexMap::new()),
            use_git: false,
        }
    }

    pub(crate) const fn with_git(mut self, use_git: bool) -> Self {
        self.use_git = use_git;
        self
    }

    pub(crate) fn insert(
        &mut self,
        src: PathBuf,
        destination: PathBuf,
        date_source: Option<DateSource>,
    ) {
        if src != destination {
            Arc::make_mut(&mut self.changes).insert(
                src,
                PlannedChange {
                    destination,
                    date_source,
                },
            );
        }
    }

    /// Borrow the same complete paths for preflight and undo validation.
    pub(crate) fn final_destinations(&self) -> impl Iterator<Item = (&Path, &Path)> {
        self.changes
            .iter()
            .map(|(src, change)| (src.as_path(), change.destination.as_path()))
    }

    /// Whether the plan moves files with `git mv`.
    pub(crate) const fn uses_git(&self) -> bool {
        self.use_git
    }

    /// Carries out the actions in collection order and stops at the first
    /// failure. Every completed step is recorded in `journal`, also when a
    /// later one fails.
    #[cfg(test)]
    pub(crate) fn execute(&self, journal: &mut Journal) -> Result<()> {
        self.execute_with_progress(journal, |_| Ok(()))
    }

    /// Report zero before the first write, then each completed, journaled change.
    pub(crate) fn execute_with_progress(
        &self,
        journal: &mut Journal,
        mut progress: impl FnMut(usize) -> Result<()>,
    ) -> Result<()> {
        progress(0)?;
        for (index, (src, change)) in self.changes.iter().enumerate() {
            if let Some(path) = change.required_directory(src)
                && create_directory(path)?
            {
                journal.created_directory(path);
            }
            move_path(self.use_git, src, &change.destination)?;
            journal.moved(src, &change.destination);
            progress(index.saturating_add(1))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combined_changes_record_only_completed_moves_and_one_new_directory() {
        let root = tempfile::tempdir().unwrap();
        let at = |name: &str| root.path().join(name);
        std::fs::write(at("A.jpg"), "first").unwrap();
        std::fs::write(at("B.jpg"), "second").unwrap();
        let mut plan = Plan::new();
        plan.insert(at("A.jpg"), at("day/a.jpg"), Some(DateSource::Path));
        plan.insert(at("B.jpg"), at("day/b.jpg"), Some(DateSource::Exif));
        plan.insert(at("missing.jpg"), at("day/m.jpg"), None);
        crate::ocd::preflight::check(&plan).unwrap();
        assert!(!at("day").exists());

        let mut journal = Journal::default();
        let mut counts = Vec::new();
        let error = plan
            .execute_with_progress(&mut journal, |n| {
                counts.push(n);
                Ok(())
            })
            .unwrap_err();
        assert_eq!(counts, [0, 1, 2]);
        assert!(error.to_string().contains("missing.jpg"));
        assert_eq!(std::fs::read_to_string(at("day/a.jpg")).unwrap(), "first");
        assert_eq!(std::fs::read_to_string(at("day/b.jpg")).unwrap(), "second");
        let quote = |name: &str| crate::ocd::journal::shell_quoted(&at(name)).unwrap();
        for (git, command) in [(false, "mv"), (true, "git mv")] {
            assert_eq!(
                journal.undo_script(git).unwrap(),
                format!(
                    "{command} {} {}\n{command} {} {}\nrmdir {}\n",
                    quote("day/b.jpg"),
                    quote("B.jpg"),
                    quote("day/a.jpg"),
                    quote("A.jpg"),
                    quote("day")
                )
            );
        }
    }

    #[test]
    fn combined_changes_check_full_targets_and_keep_existing_directories() {
        let root = tempfile::tempdir().unwrap();
        let at = |name: &str| root.path().join(name);
        std::fs::create_dir(at("day")).unwrap();
        std::fs::write(at("A"), "first").unwrap();
        std::fs::write(at("day/a"), "occupied").unwrap();
        let mut plan = Plan::new();
        plan.insert(at("A"), at("day/a"), None);
        assert!(
            crate::ocd::preflight::check(&plan)
                .unwrap_err()
                .to_string()
                .contains("would overwrite")
        );
        std::fs::remove_file(at("day/a")).unwrap();
        crate::ocd::preflight::check(&plan).unwrap();
        let mut journal = Journal::default();
        plan.execute(&mut journal).unwrap();
        assert!(!journal.undo_script(false).unwrap().contains("rmdir"));
        assert_eq!(std::fs::read_to_string(at("day/a")).unwrap(), "first");
    }

    #[test]
    fn execute_renames_files_and_moves_them_into_new_directories() {
        let root = tempfile::tempdir().unwrap();
        let at = |name: &str| root.path().join(name);
        std::fs::write(at("a.txt"), "a").unwrap();
        std::fs::write(at("b.jpg"), "b").unwrap();

        let mut plan = Plan::new();
        plan.insert(at("a.txt"), at("c.txt"), None);
        plan.insert(at("b.jpg"), at("2021-03-03/b.jpg"), None);
        let mut journal = Journal::default();
        plan.execute(&mut journal).unwrap();

        let quoted = |name: &str| crate::ocd::journal::shell_quoted(&at(name)).unwrap();
        assert_eq!(
            journal.undo_script(false).unwrap(),
            format!(
                "mv {} {}\nrmdir {}\nmv {} {}\n",
                quoted("2021-03-03/b.jpg"),
                quoted("b.jpg"),
                quoted("2021-03-03"),
                quoted("c.txt"),
                quoted("a.txt"),
            )
        );
        assert!(!at("a.txt").exists() && !at("b.jpg").exists());
        assert_eq!(std::fs::read_to_string(at("c.txt")).unwrap(), "a");
        assert_eq!(
            std::fs::read_to_string(at("2021-03-03/b.jpg")).unwrap(),
            "b"
        );
    }

    #[test]
    fn execute_stops_at_the_first_failure_and_names_the_file() {
        let root = tempfile::tempdir().unwrap();
        let at = |name: &str| root.path().join(name);
        std::fs::write(at("z.txt"), "z").unwrap();

        let mut plan = Plan::new();
        plan.insert(at("missing.txt"), at("m.txt"), None);
        plan.insert(at("z.txt"), at("y.txt"), None);
        let mut journal = Journal::default();
        let error = plan.execute(&mut journal).unwrap_err().to_string();
        assert!(journal.is_empty(), "nothing was done before the failure");

        assert!(error.starts_with("failed to move "), "{error}");
        assert!(error.contains("missing.txt"), "{error}");
        assert!(at("z.txt").exists(), "later actions must not run");
    }
}
