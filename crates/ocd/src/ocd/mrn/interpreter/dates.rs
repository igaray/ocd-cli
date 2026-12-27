//! One cache per collection, shared by initial ordering and interpretation.
use super::Interpreter;
use crate::ocd::date::{DateSource, working_path_date};
use anyhow::Result;
use chrono::NaiveDate;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Dates {
    exif: HashMap<PathBuf, Option<NaiveDate>>,
    filesystem: HashMap<PathBuf, Option<NaiveDate>>,
}

impl Dates {
    /// Only physical observations (including misses) are stable across rules.
    pub fn find(
        &mut self,
        interpreter: &mut Interpreter<'_>,
        path: &Path,
        sources: &[DateSource],
        name: Option<&str>,
        folder: Option<NaiveDate>,
    ) -> Result<Option<(DateSource, NaiveDate)>> {
        for &source in sources {
            let day = match source {
                DateSource::Path => working_path_date(path, name, folder)?.map(|(_, day)| day),
                DateSource::Exif => *self
                    .exif
                    .entry(path.to_owned())
                    .or_insert_with(|| interpreter.effects.exif_date(path)),
                DateSource::Filesystem => *self
                    .filesystem
                    .entry(path.to_owned())
                    .or_insert_with(|| interpreter.effects.filesystem_date(path)),
            };
            interpreter.output.date_lookup(path, source, day);
            if let Some(day) = day {
                return Ok(Some((source, day)));
            }
        }
        Ok(None)
    }
}
