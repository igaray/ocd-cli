//! Option types shared by the subcommands: [`Mode`], [`Verbosity`] and [`OutputArgs`].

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

/// Presentation controls shared by MRN and TSS.
#[derive(Clone, Debug, clap::Args)]
pub(super) struct OutputArgs {
    /// Show a short plan by default. -v adds a summary, -vv shows details,
    /// -vvv or more also sends diagnostics to stderr.
    #[arg(short = 'v', action = clap::ArgAction::Count, verbatim_doc_comment)]
    pub(super) verbosity: u8,

    #[arg(
        long,
        help = "Suppress plans and debug output, not prompts, warnings or errors."
    )]
    pub(super) silent: bool,
}

impl OutputArgs {
    pub(super) const fn verbosity(&self) -> Verbosity {
        Verbosity::new(self.silent, self.verbosity)
    }
}

/// CLI controls for planning Git moves and carrying out a reviewed plan.
#[derive(Clone, Debug, clap::Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent command-line flags"
)]
pub(super) struct ExecutionArgs {
    #[arg(long, help = "Preview the plan without changing the filesystem.")]
    pub(super) dry_run: bool,

    #[arg(short = 'u', long, help = "Create undo script.")]
    pub(super) undo: bool,

    #[arg(long, help = "Do not ask for confirmation.")]
    yes: bool,

    #[arg(long, help = "Rename files by calling `git mv`.")]
    pub(super) git: bool,
}

impl ExecutionArgs {
    pub(super) const fn options(&self) -> super::execution::Execution {
        super::execution::Execution {
            dry_run: self.dry_run,
            undo: self.undo,
            yes: self.yes,
        }
    }
}
