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
use indicatif::ProgressBar;
use std::path::Path;
use std::path::PathBuf;

/// Always a complete path, including the final filename.
#[derive(Debug)]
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
    pub(crate) changes: IndexMap<PathBuf, PlannedChange>,
    use_git: bool,
}

impl Plan {
    pub(crate) fn new() -> Self {
        Self {
            changes: IndexMap::new(),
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
            self.changes.insert(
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
    /// later one fails. `progress` counts the completed moves: it is finished
    /// once every action succeeded and abandoned on failure.
    pub(crate) fn execute(&self, journal: &mut Journal, progress: &ProgressBar) -> Result<()> {
        let result = self.execute_steps(journal, progress);
        if result.is_ok() {
            progress.finish();
        } else {
            progress.abandon();
        }
        result
    }

    fn execute_steps(&self, journal: &mut Journal, progress: &ProgressBar) -> Result<()> {
        for (src, change) in &self.changes {
            if let Some(path) = change.required_directory(src)
                && create_directory(path)?
            {
                journal.created_directory(path);
            }
            move_path(self.use_git, src, &change.destination)?;
            journal.moved(src, &change.destination);
            progress.inc(1);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use indicatif::ProgressDrawTarget;

    /// A bar with a visible length that draws nothing, for asserting progress.
    fn hidden_bar(total: u64) -> ProgressBar {
        ProgressBar::with_draw_target(Some(total), ProgressDrawTarget::hidden())
    }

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
        let progress = hidden_bar(3);
        let error = plan.execute(&mut journal, &progress).unwrap_err();
        assert!(error.to_string().contains("missing.jpg"));
        assert_eq!(
            progress.position(),
            2,
            "only the two completed moves count as progress"
        );
        assert_eq!(progress.length(), Some(3));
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
        plan.execute(&mut journal, &hidden_bar(1)).unwrap();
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
        let progress = hidden_bar(2);
        plan.execute(&mut journal, &progress).unwrap();
        assert_eq!(progress.position(), 2, "successful moves fill the bar");
        assert_eq!(progress.length(), Some(2));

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
        let progress = hidden_bar(2);
        let error = plan
            .execute(&mut journal, &progress)
            .unwrap_err()
            .to_string();
        assert!(journal.is_empty(), "nothing was done before the failure");
        assert_eq!(progress.position(), 0, "a failed move is not progress");
        assert_eq!(progress.length(), Some(2));

        assert!(error.starts_with("failed to move "), "{error}");
        assert!(error.contains("missing.txt"), "{error}");
        assert!(at("z.txt").exists(), "later actions must not run");
    }

    #[test]
    fn progress_stops_at_the_completed_moves_on_failure() {
        let root = tempfile::tempdir().unwrap();
        let at = |name: &str| root.path().join(name);
        std::fs::write(at("a.txt"), "a").unwrap();
        std::fs::write(at("b.txt"), "b").unwrap();

        let mut plan = Plan::new();
        plan.insert(at("a.txt"), at("day/a.txt"), None);
        plan.insert(at("b.txt"), at("day/b.txt"), None);
        plan.insert(at("missing.txt"), at("day/m.txt"), None);
        let progress = hidden_bar(3);
        plan.execute(&mut Journal::default(), &progress)
            .unwrap_err();

        assert_eq!(
            progress.position(),
            2,
            "the two completed moves are the only progress"
        );
        assert_eq!(progress.length(), Some(3));
        assert!(at("day/a.txt").exists() && at("day/b.txt").exists());
    }
}
