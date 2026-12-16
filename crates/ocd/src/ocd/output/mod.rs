//! CLI presentation policy shared by MRN and TSS.
mod mrn;
mod plan;
use crate::ocd::options::Verbosity;
use crate::ocd::plan::Plan;

#[derive(Debug)]
pub(crate) struct Output {
    verbosity: Verbosity,
}

impl Output {
    pub(crate) const fn new(verbosity: Verbosity) -> Self {
        Self { verbosity }
    }

    pub(crate) fn plan(&self, plan: &Plan) {
        match self.verbosity {
            Verbosity::Silent => {}
            Verbosity::Low | Verbosity::Medium => print!("{}", plan::render_short(plan)),
            Verbosity::High | Verbosity::Debug => print!("{}", plan::render_long(plan)),
        }
    }

    pub(crate) fn creating_undo_script(&self) {
        if !self.verbosity.is_silent() {
            println!("Creating undo script.");
        }
    }
}
