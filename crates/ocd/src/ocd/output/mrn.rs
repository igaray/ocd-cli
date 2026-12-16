use super::Output;
use crate::ocd::options::Verbosity;
use std::fmt::{Debug, Display};
use std::path::Path;

impl Output {
    pub(crate) fn program(&self, program: &impl Debug) {
        if self.verbosity == Verbosity::Debug {
            eprintln!("{program:#?}");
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
            eprintln!("Applying");
            eprintln!("    index:       {index}");
            eprintln!("    src:         {}", src.display());
            eprintln!("    name:        {}", name());
            eprintln!("    instruction: {instruction}");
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
            eprintln!("    filename:        {filename:?}");
            eprintln!("    match_pattern:   {match_pattern:?}");
            eprintln!("    replace_pattern: {replace_pattern:?}");
            eprintln!("    florb matches:   {matches:?}");
        } else {
            eprintln!("    Pattern {match_pattern:?} does not match {filename:?}: name kept");
        }
    }
}
