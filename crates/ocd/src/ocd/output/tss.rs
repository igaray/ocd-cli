use super::Output;
use crate::ocd::date::DateSource;
use crate::ocd::options::Verbosity;
use chrono::NaiveDate;
use std::path::Path;

impl Output {
    pub(crate) fn date_sources(&self, sources: &[DateSource]) {
        if self.verbosity == Verbosity::Debug {
            tracing::debug!("Date sources: {sources:?}");
        }
    }

    pub(crate) fn date_lookup(&self, file: &Path, source: DateSource, date: Option<NaiveDate>) {
        if self.verbosity == Verbosity::Debug {
            let path = file.display();
            if let Some(day) = date {
                tracing::debug!("{path}: selected {source:?}: {day}");
            } else {
                tracing::debug!("{path}: {source:?}: no usable date");
            }
        }
    }

    pub(crate) fn skipped(&self, file: &Path, reason: &str) {
        if self.verbosity == Verbosity::Debug {
            tracing::debug!("{}: skipped: {reason}", file.display());
        }
    }
}
