//! Carries out a finished [`Plan`]: check it, present it, ask for confirmation,
//! execute, and write the undo script. Shared by every command that builds a
//! plan, so this is the one place where a plan reaches the terminal and the
//! filesystem.

use crate::ocd::files::UNDO_SCRIPT;
use crate::ocd::files::write_undo_script;
use crate::ocd::journal::Journal;
use crate::ocd::journal::shell_quoted;
use crate::ocd::options::Verbosity;
use crate::ocd::plan::Plan;
use crate::ocd::preflight;
use crate::ocd::prompt::user_confirm;
use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use std::path::Path;

/// How a plan is shown before it is executed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presentation {
    /// One aligned line per action.
    Short,
    /// A block of lines per action.
    Long,
}

/// The options that decide what happens to a plan.
#[derive(Clone, Copy, Debug)]
pub struct Execution {
    /// Change nothing on the filesystem.
    pub dry_run: bool,
    /// Write `undo.sh` after executing.
    pub undo: bool,
    /// Execute without asking for confirmation.
    pub yes: bool,
    /// Controls the progress message; the plan itself is shown per `Presentation`.
    pub verbosity: Verbosity,
}

/// Checks that `plan` is safe, presents it, then executes it unless this is a
/// dry run. An unsafe plan is an error, also in a dry run. Execution needs
/// `yes` or a confirmation from the user.
///
/// With `undo`, the undo script is written after execution from what was
/// really done, also when execution failed part way. Nothing is written for a
/// dry run, a declined confirmation or a plan that did nothing.
pub fn carry_out(
    plan: &Plan,
    presentation: Option<Presentation>,
    options: Execution,
) -> Result<()> {
    preflight::check(plan)?;
    match presentation {
        Some(Presentation::Short) => print!("{}", plan.render_short()),
        Some(Presentation::Long) => print!("{}", plan.render_long()),
        None => {}
    }
    if options.dry_run {
        return Ok(());
    }
    if options.undo {
        undo_is_possible(plan)?;
    }
    if !(options.yes || user_confirm()) {
        return Ok(());
    }
    let mut journal = Journal::default();
    let executed = plan.execute(&mut journal);
    if !options.undo || journal.is_empty() {
        return executed;
    }
    if !options.verbosity.is_silent() {
        println!("Creating undo script.");
    }
    let written = journal
        .undo_script(plan.uses_git())
        .and_then(|script| write_undo_script(&script));
    match (executed, written) {
        (Ok(()), written) => written,
        (Err(error), Ok(())) => Err(error),
        (Err(error), Err(undo_error)) => {
            // The execution failure is the one to report; do not lose the other.
            eprintln!("warning: {undo_error:#}");
            Err(error)
        }
    }
}

/// Fails, before anything is changed, when an undo script could not be
/// written afterwards: one already exists, or a path cannot be written to it.
fn undo_is_possible(plan: &Plan) -> Result<()> {
    if Path::new(UNDO_SCRIPT).symlink_metadata().is_ok() {
        bail!("{UNDO_SCRIPT} already exists; move it away or run without --undo");
    }
    for (src, dst) in plan.final_destinations()? {
        shell_quoted(&src).context("cannot write an undo script")?;
        shell_quoted(&dst).context("cannot write an undo script")?;
    }
    Ok(())
}
