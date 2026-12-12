//! A [`Plan`] maps each source path to the [`Action`] to perform on it. Commands
//! build a plan, present it, optionally write an undo script, and execute it.

use crate::ocd::date::DateSource;
use crate::ocd::files::create_directory;
use crate::ocd::files::file_name;
use crate::ocd::files::fs_rename_file;
use crate::ocd::files::move_file;
use anyhow::Context;
use anyhow::Result;
use std::collections::BTreeMap;
use std::collections::HashSet;
use std::fmt;
use std::fmt::Display;
use std::io::Write;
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
    dirs: HashSet<PathBuf>,
    use_git: bool,
}

impl Plan {
    pub(crate) fn new() -> Self {
        Self {
            dirs: HashSet::new(),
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

    pub(crate) fn create_undo(&self) -> Result<()> {
        let mut undo_file = std::fs::File::create("undo.sh").context("failed to create undo.sh")?;
        self.write_undo(&mut undo_file)
            .context("failed to write undo.sh")
    }

    fn write_undo(&self, undo_file: &mut impl Write) -> Result<()> {
        let git = if self.use_git { "git " } else { "" };
        for (src, action) in &self.actions {
            match action {
                Action::Move { path, .. } => {
                    let dst_path = path.join(file_name(src)?);
                    writeln!(
                        undo_file,
                        "{}mv \"{}\" \"{}\"",
                        git,
                        dst_path.display(),
                        src.display()
                    )?;
                }
                Action::Rename { path } => {
                    writeln!(
                        undo_file,
                        "{}mv \"{}\" \"{}\"",
                        git,
                        path.display(),
                        src.display()
                    )?;
                }
            }
        }
        for dir in &self.dirs {
            writeln!(undo_file, "rmdir {}", dir.display())?;
        }
        Ok(())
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
        move_to(&mut plan, "./long name.jpg", "./2024-2-29");
        move_to(&mut plan, "./b.jpg", "./2021-3-3");
        rename(&mut plan, "./a.txt", "./c.txt");
        assert_eq!(
            plan.render_short(),
            "./a.txt         renamed to ./c.txt    \n\
             ./b.jpg         moved to ./2021-3-3 \n\
             ./long name.jpg moved to ./2024-2-29\n"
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
        move_to(&mut plan, "./b.jpg", "./2021-3-3");
        let rule = "-".repeat(80);
        let expected = format!(
            "{rule}\nResult:\n  rename\n    - ./a.txt\n    + ./c.txt\n  move\n    \
             * date source: Some(Filename)\n    - ./b.jpg\n    > ./2021-3-3\n"
        );
        assert_eq!(plan.render_long(), expected);
    }

    #[test]
    fn clean_drops_renames_that_change_nothing_and_keeps_moves() {
        let mut plan = Plan::new().with_files(vec!["./same.txt".into(), "./old.txt".into()]);
        rename(&mut plan, "./old.txt", "./new.txt");
        move_to(&mut plan, "./b.jpg", "./2021-3-3");
        plan.clean();
        let sources: Vec<_> = plan.actions.keys().collect();
        assert_eq!(sources, [Path::new("./b.jpg"), Path::new("./old.txt")]);
    }
}
