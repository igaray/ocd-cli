//! Carries out a finished [`Plan`]: check it, present it, ask for confirmation,
//! execute, and write the undo script. Shared by every command that builds a
//! plan, so this is the one place where a plan reaches the terminal and the
//! filesystem.

use crate::ocd::files::UNDO_SCRIPT;
use crate::ocd::files::write_undo_script;
use crate::ocd::journal::Journal;
use crate::ocd::journal::shell_quoted;
use crate::ocd::output::Output;
use crate::ocd::plan::Plan;
use crate::ocd::preflight;
use crate::ocd::prompt::user_confirm;
use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use std::path::Path;

/// The options that decide what happens to a plan.
#[derive(Clone, Copy, Debug)]
pub struct Execution {
    /// Change nothing on the filesystem.
    pub dry_run: bool,
    /// Write `undo.sh` after executing.
    pub undo: bool,
    /// Execute without asking for confirmation.
    pub yes: bool,
}

/// Checks that `plan` is safe, presents it, then executes it unless this is a
/// dry run. An unsafe plan is an error, also in a dry run. Execution needs
/// `yes` or a confirmation from the user.
///
/// With `undo`, the undo script is written after execution from what was
/// really done, also when execution failed part way. Nothing is written for a
/// dry run, a declined confirmation or a plan that did nothing.
pub fn carry_out(plan: &Plan, output: &Output, options: Execution) -> Result<()> {
    if !approved(plan, output, options)? || options.dry_run || plan.changes.is_empty() {
        return Ok(());
    }
    execute_checked(plan, options.undo, |_| Ok(())).report(output)
}

/// No side effects before confirmation. A dry run is an explicit request
/// to review, not permission to execute.
pub(super) fn approved(plan: &Plan, output: &Output, options: Execution) -> Result<bool> {
    preflight::check(plan)?;
    output.plan(plan);
    if plan.changes.is_empty() || options.dry_run {
        return Ok(options.dry_run || options.yes);
    }
    if options.undo {
        undo_is_possible(plan)?;
    }
    Ok(options.yes || user_confirm())
}

/// Only call after preflight, undo checks and approval. Publish the journal
/// even on partial failure, before any terminal reporting can fail.
pub(super) fn execute_checked(
    plan: &Plan,
    undo: bool,
    progress: impl FnMut(usize) -> Result<()>,
) -> Outcome {
    let mut journal = Journal::default();
    let mut completed = 0;
    let mut outside_move = false;
    let mut progress = progress;
    let executed = plan.execute_with_progress(&mut journal, |n| {
        completed = n;
        progress(n).inspect_err(|_| outside_move = true)
    });
    let written = (undo && !journal.is_empty()).then(|| {
        journal
            .undo_script(plan.uses_git())
            .and_then(|script| write_undo_script(&script))
    });
    Outcome {
        completed,
        outside_move,
        executed,
        written,
    }
}

/// Defer messages until the TUI has restored the terminal.
pub(super) struct Outcome {
    pub(super) completed: usize,
    pub(super) outside_move: bool,
    pub(super) executed: Result<()>,
    pub(super) written: Option<Result<()>>,
}

impl Outcome {
    /// History persistence can take time. A changed destination or snapshot
    /// discovered afterwards aborts before the first move, not during it.
    pub(super) const fn blocked(error: anyhow::Error) -> Self {
        Self {
            completed: 0,
            outside_move: true,
            executed: Err(error),
            written: None,
        }
    }

    pub(super) fn report(self, output: &Output) -> Result<()> {
        let Self {
            executed, written, ..
        } = self;
        let Some(written) = written else {
            return executed;
        };
        output.creating_undo_script();
        match (executed, written) {
            (Ok(()), written) => written,
            (Err(error), Ok(())) => Err(error),
            (Err(error), Err(undo_error)) => {
                // The execution failure is the one to report; do not lose the other.
                Output::warning(&undo_error);
                Err(error)
            }
        }
    }
}

/// Fails, before anything is changed, when an undo script could not be
/// written afterwards: one already exists, or a path cannot be written to it.
pub(super) fn undo_is_possible(plan: &Plan) -> Result<()> {
    if Path::new(UNDO_SCRIPT).symlink_metadata().is_ok() {
        bail!("{UNDO_SCRIPT} already exists; move it away or run without --undo");
    }
    for (src, dst) in plan.final_destinations() {
        shell_quoted(src).context("cannot write an undo script")?;
        shell_quoted(dst).context("cannot write an undo script")?;
    }
    Ok(())
}
