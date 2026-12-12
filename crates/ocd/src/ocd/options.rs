//! Option types shared by the subcommands: [`Mode`], [`Verbosity`] and [`Speaker`].

use clap::ValueEnum;
use std::fmt;

/// File processing mode, filters only regular files, only directories, or both.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, ValueEnum)]
pub(crate) enum Mode {
    All,
    Directories,
    Files,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, ValueEnum)]
pub(crate) enum Verbosity {
    Silent,
    Low,
    Medium,
    High,
    Debug,
}

impl Verbosity {
    pub(crate) fn new(silent: bool, level: u8) -> Verbosity {
        match (silent, level) {
            (true, _) => Verbosity::Silent,
            (false, 0) => Verbosity::Low,
            (false, 1) => Verbosity::Medium,
            (false, 2) => Verbosity::High,
            (false, _) => Verbosity::Debug,
        }
    }

    pub(crate) fn is_silent(&self) -> bool {
        matches!(self, Verbosity::Silent)
    }
}

impl fmt::Display for Verbosity {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

pub(crate) trait Speaker {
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
