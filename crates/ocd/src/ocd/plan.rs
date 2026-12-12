//! A [`Plan`] maps each source path to the [`Action`] to perform on it. Commands
//! build a plan, present it, optionally write its undo script, and execute it.
//! Only [`Plan::execute`] touches the filesystem.

use crate::ocd::date::DateSource;
use crate::ocd::files::create_directory;
use crate::ocd::files::file_name;
use crate::ocd::files::fs_rename_file;
use crate::ocd::files::move_file;
use anyhow::Result;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fmt;
use std::fmt::Display;
use std::path::Path;
use std::path::PathBuf;

/// An action on a file can be either move the file to a new directory,
/// or rename the file.
/// The date source included in the Move variant is a bit of a hack.
/// It is intended to help track where the date was obtained from, and should
/// probably either be a field in a struct that wraps this enum, or be present
/// in both variants. Since at this time, the date source is only tracked for
/// the `Move` variant which is only used in the Time Stamp Sorted utility, it
/// is inluded there.
#[derive(Debug)]
pub enum Action {
    Move {
        date_source: Option<DateSource>,
        path: PathBuf,
    },
    Rename {
        path: PathBuf,
    },
}

impl Action {
    /// Where the action sends its file: the new name, or the directory.
    pub(crate) fn path(&self) -> &Path {
        match self {
            Self::Move { path, .. } | Self::Rename { path } => path,
        }
    }
}

impl Action {
    /// The complete path of `src` after the action: the new name, or the
    /// directory joined with the file name of `src`.
    pub(crate) fn destination(&self, src: &Path) -> Result<PathBuf> {
        Ok(match self {
            Self::Move { path, .. } => path.join(file_name(src)?),
            Self::Rename { path } => path.clone(),
        })
    }
}

impl Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

/// A plan consists of a mapping from file names to actions on said filenames.
/// An action can be either a move, in which case when the plan is executed the
/// file will be moved to said directory, or a rename.
/// The plan also stores some metadata, such as the set of directories that are
/// created (to include deletion instructions in an undo file), whether or not
/// git is to be used to perform actions on the filesystem.
pub struct Plan {
    pub(crate) actions: BTreeMap<PathBuf, Action>,
    dirs: BTreeSet<PathBuf>,
    use_git: bool,
}

impl Plan {
    pub(crate) const fn new() -> Self {
        Self {
            dirs: BTreeSet::new(),
            actions: BTreeMap::new(),
            use_git: false,
        }
    }

    pub(crate) const fn with_git(mut self, use_git: bool) -> Self {
        self.use_git = use_git;
        self
    }

    pub(crate) fn with_files(mut self, files: Vec<PathBuf>) -> Self {
        for file in files {
            self.insert(file.clone(), Action::Rename { path: file });
        }
        self
    }

    /// Removes all actions in plan which would result in the file being renamed
    /// into itself or moved into the current directory.
    pub(crate) fn clean(&mut self) {
        // Retains only the elements specified by the predicate.
        // In other words, remove all pairs for which the predicate returns false.
        self.actions.retain(|src, action| match action {
            Action::Move { .. } => true,
            Action::Rename { path } => src != path,
        });
    }

    pub(crate) fn insert(&mut self, src: PathBuf, action: Action) {
        if let Action::Move { path, .. } = &action {
            // In the case of a move, the program will have created a
            // directory into which the file will be moved, and it must be
            // remembered so that the undo script can remove it.
            self.dirs.insert(path.clone());
        }
        self.actions.insert(src, action);
    }

    /// Every source with the complete path it ends up at.
    pub(crate) fn final_destinations(&self) -> Result<BTreeMap<PathBuf, PathBuf>> {
        self.actions
            .iter()
            .map(|(src, action)| Ok((src.clone(), action.destination(src)?)))
            .collect()
    }

    /// One line per action, with sources and destinations in aligned columns.
    pub(crate) fn render_short(&self) -> String {
        let widest = |lengths: &mut dyn Iterator<Item = usize>| lengths.max().unwrap_or(0);
        let msl = widest(&mut self.actions.keys().map(|src| path_length(src)));
        let mdl = widest(
            &mut self
                .actions
                .values()
                .map(|action| path_length(action.path())),
        );
        let lines: Vec<String> = self
            .actions
            .iter()
            .map(|(src, action)| {
                let verb = match action {
                    Action::Move { .. } => "moved to",
                    Action::Rename { .. } => "renamed to",
                };
                let (src, dst) = (src.display(), action.path().display());
                format!("{src:<msl$} {verb} {dst:<mdl$}")
            })
            .collect();
        text_of(&lines)
    }

    /// A block of lines per action, under a `Result:` heading.
    pub(crate) fn render_long(&self) -> String {
        let mut lines = vec!["-".repeat(80), "Result:".to_string()];
        for (src, action) in &self.actions {
            match action {
                Action::Move { date_source, path } => {
                    lines.push("  move".to_string());
                    lines.push(format!("    * date source: {date_source:?}"));
                    lines.push(format!("    - {}", src.display()));
                    lines.push(format!("    > {}", path.display()));
                }
                Action::Rename { path } => {
                    lines.push("  rename".to_string());
                    lines.push(format!("    - {}", src.display()));
                    lines.push(format!("    + {}", path.display()));
                }
            }
        }
        text_of(&lines)
    }

    pub(crate) fn execute(&self) -> Result<()> {
        for (src, action) in &self.actions {
            match action {
                Action::Move { path, .. } => {
                    create_directory(path)?;
                    move_file(src, path)?;
                }
                Action::Rename { path } => {
                    fs_rename_file(self.use_git, src, path)?;
                }
            }
        }
        Ok(())
    }

    /// A shell script that reverses the plan: it moves every file back, then
    /// removes the directories that moves created, in path order.
    pub(crate) fn undo_script(&self) -> Result<String> {
        let git = if self.use_git { "git " } else { "" };
        let mut lines = Vec::new();
        for (src, action) in &self.actions {
            let current = action.destination(src)?;
            lines.push(format!(
                "{git}mv \"{}\" \"{}\"",
                current.display(),
                src.display()
            ));
        }
        for dir in &self.dirs {
            lines.push(format!("rmdir {}", dir.display()));
        }
        Ok(text_of(&lines))
    }
}

/// The lines as one text, each ended by a newline.
fn text_of(lines: &[String]) -> String {
    let mut text = lines.join("\n");
    if !lines.is_empty() {
        text.push('\n');
    }
    text
}

/// The number of characters `path` takes when displayed.
fn path_length(path: &Path) -> usize {
    path.display().to_string().chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rename(plan: &mut Plan, src: &str, dst: &str) {
        let path = PathBuf::from(dst);
        plan.insert(PathBuf::from(src), Action::Rename { path });
    }

    fn move_to(plan: &mut Plan, src: &str, dir: &str) {
        let action = Action::Move {
            date_source: Some(DateSource::Filename),
            path: PathBuf::from(dir),
        };
        plan.insert(PathBuf::from(src), action);
    }

    #[test]
    fn an_empty_plan_renders_no_short_lines() {
        assert_eq!(Plan::new().render_short(), "");
    }

    #[test]
    fn short_rendering_aligns_both_columns_in_source_order() {
        let mut plan = Plan::new();
        move_to(&mut plan, "./long name.jpg", "./2024-02-29");
        move_to(&mut plan, "./b.jpg", "./2021-03-03");
        rename(&mut plan, "./a.txt", "./c.txt");
        assert_eq!(
            plan.render_short(),
            "./a.txt         renamed to ./c.txt     \n\
             ./b.jpg         moved to ./2021-03-03\n\
             ./long name.jpg moved to ./2024-02-29\n"
        );
    }

    #[test]
    fn column_widths_count_characters_not_bytes() {
        let mut plan = Plan::new();
        rename(&mut plan, "é", "x");
        rename(&mut plan, "ab", "y");
        assert_eq!(plan.render_short(), "ab renamed to y\né  renamed to x\n");
    }

    #[test]
    fn long_rendering_lists_each_action_under_a_heading() {
        let mut plan = Plan::new();
        rename(&mut plan, "./a.txt", "./c.txt");
        move_to(&mut plan, "./b.jpg", "./2021-03-03");
        let rule = "-".repeat(80);
        let expected = format!(
            "{rule}\nResult:\n  rename\n    - ./a.txt\n    + ./c.txt\n  move\n    \
             * date source: Some(Filename)\n    - ./b.jpg\n    > ./2021-03-03\n"
        );
        assert_eq!(plan.render_long(), expected);
    }

    #[test]
    fn clean_drops_renames_that_change_nothing_and_keeps_moves() {
        let mut plan = Plan::new().with_files(vec!["./same.txt".into(), "./old.txt".into()]);
        rename(&mut plan, "./old.txt", "./new.txt");
        move_to(&mut plan, "./b.jpg", "./2021-03-03");
        plan.clean();
        let sources: Vec<_> = plan.actions.keys().collect();
        assert_eq!(sources, [Path::new("./b.jpg"), Path::new("./old.txt")]);
    }

    #[test]
    fn undo_script_moves_files_back_then_removes_directories_in_order() {
        let mut plan = Plan::new();
        move_to(&mut plan, "./x.jpg", "./2024-02-29");
        move_to(&mut plan, "./b.jpg", "./2021-03-03");
        move_to(&mut plan, "./c.jpg", "./2021-03-03");
        rename(&mut plan, "./a b.txt", "./a_b.txt");
        assert_eq!(
            plan.undo_script().unwrap(),
            "mv \"./a_b.txt\" \"./a b.txt\"\n\
             mv \"./2021-03-03/b.jpg\" \"./b.jpg\"\n\
             mv \"./2021-03-03/c.jpg\" \"./c.jpg\"\n\
             mv \"./2024-02-29/x.jpg\" \"./x.jpg\"\n\
             rmdir ./2021-03-03\n\
             rmdir ./2024-02-29\n"
        );
    }

    #[test]
    fn undo_script_uses_git_when_the_plan_does() {
        let mut plan = Plan::new().with_git(true);
        rename(&mut plan, "a", "b");
        assert_eq!(plan.undo_script().unwrap(), "git mv \"b\" \"a\"\n");
    }

    #[test]
    fn undo_script_of_an_empty_plan_is_empty() {
        assert_eq!(Plan::new().undo_script().unwrap(), "");
    }

    #[test]
    fn undo_script_rejects_a_move_of_a_path_without_a_file_name() {
        let mut plan = Plan::new();
        move_to(&mut plan, "/", "./2021-03-03");
        assert!(plan.undo_script().is_err());
    }

    #[test]
    fn execute_renames_files_and_moves_them_into_new_directories() {
        let root = tempfile::tempdir().unwrap();
        let at = |name: &str| root.path().join(name);
        std::fs::write(at("a.txt"), "a").unwrap();
        std::fs::write(at("b.jpg"), "b").unwrap();

        let mut plan = Plan::new();
        plan.insert(at("a.txt"), Action::Rename { path: at("c.txt") });
        let action = Action::Move {
            date_source: None,
            path: at("2021-03-03"),
        };
        plan.insert(at("b.jpg"), action);
        plan.execute().unwrap();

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
        plan.insert(at("missing.txt"), Action::Rename { path: at("m.txt") });
        plan.insert(at("z.txt"), Action::Rename { path: at("y.txt") });
        let error = plan.execute().unwrap_err().to_string();

        assert!(error.starts_with("failed to rename "), "{error}");
        assert!(error.contains("missing.txt"), "{error}");
        assert!(at("z.txt").exists(), "later actions must not run");
    }
}
