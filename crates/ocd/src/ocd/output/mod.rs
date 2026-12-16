//! CLI presentation policy shared by MRN and TSS.
mod mrn;
mod plan;
mod tss;

use crate::ocd::options::Verbosity;
use crate::ocd::plan::Plan;

#[derive(Debug)]
pub struct Output {
    verbosity: Verbosity,
}

impl Output {
    pub(crate) const fn new(verbosity: Verbosity) -> Self {
        Self { verbosity }
    }

    pub(crate) fn plan(&self, plan: &Plan) {
        let count = plan.actions.len();
        if count == 0 {
            if self.verbosity >= Verbosity::Medium {
                println!("No changes planned.");
            }
            return;
        }
        match self.verbosity {
            Verbosity::Silent => {}
            Verbosity::Low | Verbosity::Medium => print!("{}", plan::render_short(plan)),
            Verbosity::High | Verbosity::Debug => print!("{}", plan::render_long(plan)),
        }
        if self.verbosity >= Verbosity::Medium {
            let noun = if count == 1 { "action" } else { "actions" };
            println!("\n{count} {noun} planned.");
        }
    }

    pub(crate) fn warning(error: &anyhow::Error) {
        eprintln!("warning: {error:#}");
    }

    pub(crate) fn creating_undo_script(&self) {
        if self.verbosity >= Verbosity::Medium {
            println!("Creating undo script.");
        }
    }
}
