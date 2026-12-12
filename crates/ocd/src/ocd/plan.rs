//! A [`Plan`] maps each source path to the [`Action`] to perform on it. Commands
//! build a plan, present it, optionally write an undo script, and execute it.

use crate::ocd::date::DateSource;
use crate::ocd::files::create_directory;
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
pub(crate) enum Action {
    Move {
        date_source: Option<DateSource>,
        path: PathBuf,
    },
    Rename {
        path: PathBuf,
    },
}

impl Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

/// A plan consists of a mapping from file names to actions on said filenames.
/// An action can be either a move, in which case when the plan is executed the
/// file will be moved to said directory, or a rename.
/// The plan also stores some metadata, such as the set of directories that are
/// created (to include deletion instructions in an undo file), whether or not
/// git is to be used to perform actions on the filesystem, and string lengths
/// for presentation.
pub(crate) struct Plan {
    pub(crate) actions: BTreeMap<PathBuf, Action>,
    dirs: HashSet<PathBuf>,
    use_git: bool,
    max_src_len: usize,
    max_dst_len: usize,
}

impl Plan {
    pub(crate) fn new() -> Self {
        Plan {
            dirs: HashSet::new(),
            actions: BTreeMap::new(),
            use_git: false,
            max_src_len: 0,
            max_dst_len: 0,
        }
    }

    pub(crate) fn with_git(mut self, use_git: bool) -> Self {
        self.use_git = use_git;
        self
    }

    pub(crate) fn with_files(mut self, files: Vec<PathBuf>) -> Self {
        for file in files {
            self.insert(file.clone(), Action::Rename { path: file.clone() });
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
        })
    }

    pub(crate) fn insert(&mut self, src: PathBuf, action: Action) {
        let path = match action {
            Action::Move { ref path, .. } => {
                // In the case of a move, the program will have created a
                // directory into which the file will be moved, and it must be
                // remembered so that the undo script can remove it.
                self.dirs.insert(path.clone());
                path
            }
            Action::Rename { ref path } => path,
        };

        // Maximum source character length
        let msl = path_length(&src);
        if msl > self.max_src_len {
            self.max_src_len = msl
        }
        // Maximum destination character length
        let mdl = path_length(path);
        if mdl > self.max_dst_len {
            self.max_dst_len = mdl
        }
        self.actions.insert(src, action);
    }

    pub(crate) fn present_short(&self) {
        let msl = self.max_src_len;
        let mdl = self.max_dst_len;
        for (src, action) in &self.actions {
            match action {
                Action::Move { path, .. } => {
                    println!("{:<msl$} moved to {:<mdl$}", src.display(), path.display(),);
                }
                Action::Rename { path } => {
                    println!(
                        "{:<msl$} renamed to {:<mdl$}",
                        src.display(),
                        path.display(),
                    );
                }
            }
        }
    }

    pub(crate) fn present_long(&self) {
        println!(
            "--------------------------------------------------------------------------------"
        );
        println!("Result:");
        for (src, action) in &self.actions {
            match action {
                Action::Move { date_source, path } => {
                    println!("  move");
                    println!("    * date source: {date_source:?}");
                    println!("    - {}", src.display());
                    println!("    > {}", path.display());
                }
                Action::Rename { path } => {
                    println!("  rename");
                    println!("    - {}", src.display());
                    println!("    + {}", path.display());
                }
            }
        }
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
            };
        }
        Ok(())
    }

    pub(crate) fn create_undo(&self) -> Result<()> {
        let mut undo_file = std::fs::File::create("undo.sh").context("failed to create undo.sh")?;
        self.write_undo(&mut undo_file)
            .context("failed to write undo.sh")
    }

    fn write_undo(&self, undo_file: &mut impl Write) -> std::io::Result<()> {
        let git = if self.use_git { "git " } else { "" };
        for (src, action) in &self.actions {
            match action {
                Action::Move { path, .. } => {
                    let mut dst_path = PathBuf::new();
                    dst_path.push(path);
                    dst_path.push(src.file_name().unwrap());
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
            };
        }
        for dir in &self.dirs {
            writeln!(undo_file, "rmdir {}", dir.display())?;
        }
        Ok(())
    }
}

fn path_length(path: &Path) -> usize {
    path.as_os_str()
        .to_str()
        .expect("Unable to convert file path into string.")
        .chars()
        .count()
}
