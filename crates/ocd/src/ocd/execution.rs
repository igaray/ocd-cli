//! Carries out a finished [`Plan`]: check it, present it, write the undo script, ask for
//! confirmation and execute. Shared by every command that builds a plan, so
//! this is the one place where a plan reaches the terminal and the filesystem.

use crate::ocd::files::write_undo_script;
use crate::ocd::options::Verbosity;
use crate::ocd::plan::Plan;
use crate::ocd::preflight;
use crate::ocd::prompt::user_confirm;
use anyhow::Result;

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
    /// Write `undo.sh` before executing.
    pub undo: bool,
    /// Execute without asking for confirmation.
    pub yes: bool,
    /// Controls the progress message; the plan itself is shown per `Presentation`.
    pub verbosity: Verbosity,
}

/// Checks that `plan` is safe, presents it, then writes the undo script and
/// executes unless this is a dry run. An unsafe plan is an error, also in a
/// dry run. Execution needs `yes` or a confirmation from the user.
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
        if !options.verbosity.is_silent() {
            println!("Creating undo script.");
        }
        write_undo_script(&plan.undo_script()?)?;
    }
    if options.yes || user_confirm() {
        plan.execute()?;
    }
    Ok(())
}
