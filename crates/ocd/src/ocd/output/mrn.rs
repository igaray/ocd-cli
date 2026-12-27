use super::Output;
use crate::ocd::options::Verbosity;
use std::fmt::{Debug, Display};
use std::path::Path;

impl Output {
    pub(crate) fn program(&self, program: &impl Debug) {
        if self.verbosity == Verbosity::Debug {
            tracing::debug!("{program:#?}");
        }
    }

    // Rebuilding the current name costs an allocation; only do it for Debug.
    pub(crate) fn instruction(
        &self,
        index: usize,
        src: &Path,
        name: impl FnOnce() -> String,
        instruction: &impl Display,
    ) {
        if self.verbosity == Verbosity::Debug {
            tracing::debug!(
                "Applying\n    index:       {index}\n    src:         {}\n    name:        {}\n    instruction: {instruction}",
                src.display(),
                name()
            );
        }
    }

    pub(crate) fn pattern(
        &self,
        filename: &str,
        match_pattern: &impl Debug,
        replace_pattern: &impl Debug,
        captures: Option<&[String]>,
    ) {
        if self.verbosity != Verbosity::Debug {
            return;
        }
        if let Some(matches) = captures {
            tracing::debug!(
                "    filename:        {filename:?}\n    match_pattern:   {match_pattern:?}\n    replace_pattern: {replace_pattern:?}\n    florb matches:   {matches:?}"
            );
        } else {
            tracing::debug!("    Pattern {match_pattern:?} does not match {filename:?}: name kept");
        }
    }
}
