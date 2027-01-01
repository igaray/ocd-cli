//! CLI presentation policy shared by MRN and TSS.
mod mrn;
mod plan;
mod tss;

use crate::ocd::options::Verbosity;
use crate::ocd::plan::Plan;
use indicatif::ProgressBar;

#[derive(Debug)]
pub struct Output {
    verbosity: Verbosity,
}

impl Output {
    pub(crate) const fn new(verbosity: Verbosity) -> Self {
        Self { verbosity }
    }

    pub(crate) fn plan(&self, plan: &Plan) {
        let count = plan.changes.len();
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

    /// A progress bar for executing `total` planned changes. Silent output
    /// hides it; a visible bar draws on stderr and indicatif hides it by
    /// itself when stderr is not a terminal.
    pub(crate) fn progress_bar(&self, total: usize) -> ProgressBar {
        match u64::try_from(total) {
            Ok(length) if self.verbosity != Verbosity::Silent => ProgressBar::new(length),
            _ => ProgressBar::hidden(),
        }
    }

    pub(crate) fn creating_undo_script(&self) {
        if self.verbosity >= Verbosity::Medium {
            println!("Creating undo script.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_output_hides_the_progress_bar_and_other_levels_keep_the_total() {
        let silent = Output::new(Verbosity::Silent).progress_bar(3);
        assert!(silent.is_hidden());
        assert_eq!(silent.length(), None);

        let visible = Output::new(Verbosity::Low).progress_bar(3);
        assert_eq!(visible.length(), Some(3));
    }
}
