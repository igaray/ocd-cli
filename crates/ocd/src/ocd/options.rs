//! Option types shared by the subcommands: [`Mode`], [`Verbosity`] and [`Speaker`].

use clap::ValueEnum;
use std::fmt;

/// File processing mode, filters only regular files, only directories, or both.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, ValueEnum)]
pub enum Mode {
    All,
    Directories,
    Files,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, ValueEnum)]
pub enum Verbosity {
    Silent,
    Low,
    Medium,
    High,
    Debug,
}

impl Verbosity {
    pub(crate) const fn new(silent: bool, level: u8) -> Self {
        match (silent, level) {
            (true, _) => Self::Silent,
            (false, 0) => Self::Low,
            (false, 1) => Self::Medium,
            (false, 2) => Self::High,
            (false, _) => Self::Debug,
        }
    }
}

impl fmt::Display for Verbosity {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

pub const VERBOSITY_HELP: &str = "Show a short plan by default. -v adds a summary, -vv shows details,\n-vvv or more also sends diagnostics to stderr.";
pub const SILENT_HELP: &str = "Suppress plans and debug output, not prompts, warnings or errors.";

pub trait Speaker {
    /// Default implementation:
    /// ```
    /// impl Speaker for TimeStampSortArgs {
    ///     fn verbosity(self: &Self) -> Verbosity {
    ///         crate::ocd::options::Verbosity::new(self.silent, self.verbosity)
    ///     }
    /// }
    /// ```
    fn verbosity(&self) -> Verbosity;
}
