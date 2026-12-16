use super::Output;
use crate::ocd::date::DateSource;
use crate::ocd::options::Verbosity;
use chrono::NaiveDate;
use std::path::Path;

impl Output {
    pub(crate) fn date_sources(&self, sources: &[DateSource]) {
        if self.verbosity == Verbosity::Debug {
            eprintln!("Date sources: {sources:?}");
        }
    }

    pub(crate) fn date_lookup(&self, file: &Path, source: DateSource, date: Option<NaiveDate>) {
        if self.verbosity == Verbosity::Debug {
            let path = file.display();
            match date {
                Some(day) => eprintln!("{path}: selected {source:?}: {day}"),
                None => eprintln!("{path}: {source:?}: no usable date"),
            }
        }
    }

    pub(crate) fn skipped(&self, file: &Path, reason: &str) {
        if self.verbosity == Verbosity::Debug {
            eprintln!("{}: skipped: {reason}", file.display());
        }
    }
}
