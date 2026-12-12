//! A [`Journal`] records what an executing plan has done, step by step, so the
//! undo script describes the changes that really happened. After a failure it
//! covers the completed steps and nothing else.

use anyhow::Result;
use anyhow::anyhow;
use std::path::Path;
use std::path::PathBuf;

/// One completed change to the filesystem.
#[derive(Debug, PartialEq, Eq)]
enum Step {
    /// A file or directory was moved or renamed.
    Moved { from: PathBuf, to: PathBuf },
    /// A directory was created. One that already existed is not recorded.
    CreatedDirectory(PathBuf),
}

/// The completed steps of one run, in the order they happened.
#[derive(Debug, Default)]
pub struct Journal {
    steps: Vec<Step>,
}

impl Journal {
    /// Records that `from` now lives at `to`.
    pub fn moved(&mut self, from: &Path, to: &Path) {
        self.steps.push(Step::Moved {
            from: from.to_path_buf(),
            to: to.to_path_buf(),
        });
    }

    /// Records that this run created `directory`.
    pub fn created_directory(&mut self, directory: &Path) {
        self.steps
            .push(Step::CreatedDirectory(directory.to_path_buf()));
    }

    /// Whether nothing was done.
    pub const fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// A shell script that reverses the recorded steps, last step first. A
    /// directory is therefore removed after the files moved into it have left.
    /// Moves use `git mv` when `use_git` is set.
    pub fn undo_script(&self, use_git: bool) -> Result<String> {
        let mv = if use_git { "git mv" } else { "mv" };
        let mut script = String::new();
        for step in self.steps.iter().rev() {
            let line = match step {
                Step::Moved { from, to } => {
                    format!("{mv} {} {}", shell_quoted(to)?, shell_quoted(from)?)
                }
                Step::CreatedDirectory(directory) => {
                    format!("rmdir {}", shell_quoted(directory)?)
                }
            };
            script.push_str(&line);
            script.push('\n');
        }
        Ok(script)
    }
}

/// `path` as one word of a POSIX shell command: in single quotes, where no
/// character is special, with each single quote written as `'\''`.
///
/// A path that is not valid UTF-8 cannot be written to a text script.
pub fn shell_quoted(path: &Path) -> Result<String> {
    let text = path
        .to_str()
        .ok_or_else(|| anyhow!("{} is not valid UTF-8", path.display()))?;
    Ok(format!("'{}'", text.replace('\'', r"'\''")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn journal(steps: &[(&str, &str)]) -> Journal {
        let mut journal = Journal::default();
        for (from, to) in steps {
            if from.is_empty() {
                journal.created_directory(Path::new(to));
            } else {
                journal.moved(Path::new(from), Path::new(to));
            }
        }
        journal
    }

    #[test]
    fn an_empty_journal_has_an_empty_script() {
        let journal = Journal::default();
        assert!(journal.is_empty());
        assert_eq!(journal.undo_script(false).unwrap(), "");
    }

    #[test]
    fn steps_are_reversed_last_first() {
        let journal = journal(&[("a", "b"), ("", "dir"), ("c", "dir/c"), ("d", "dir/d")]);
        assert_eq!(
            journal.undo_script(false).unwrap(),
            "mv 'dir/d' 'd'\nmv 'dir/c' 'c'\nrmdir 'dir'\nmv 'b' 'a'\n"
        );
    }

    #[test]
    fn git_is_used_for_moves_but_not_for_directories() {
        let journal = journal(&[("", "dir"), ("a", "dir/a")]);
        assert_eq!(
            journal.undo_script(true).unwrap(),
            "git mv 'dir/a' 'a'\nrmdir 'dir'\n"
        );
    }

    #[test]
    fn paths_are_quoted_so_the_shell_reads_them_literally() {
        let quoted = |path: &str| shell_quoted(Path::new(path)).unwrap();
        assert_eq!(quoted("plain.txt"), "'plain.txt'");
        assert_eq!(quoted("a b"), "'a b'");
        assert_eq!(quoted("\"$HOME\" `x` \\ *"), "'\"$HOME\" `x` \\ *'");
        assert_eq!(quoted("it's"), r"'it'\''s'");
        assert_eq!(quoted("-rf"), "'-rf'");
    }

    #[cfg(unix)]
    #[test]
    fn a_path_that_is_not_utf8_cannot_be_quoted() {
        use std::os::unix::ffi::OsStrExt;
        let path = Path::new(std::ffi::OsStr::from_bytes(b"bad\xff"));
        assert!(shell_quoted(path).is_err());
    }
}
