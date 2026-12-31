//! Preserve resolved effect inputs for diagnostics and accepted history.
use super::{Effects, SystemEffects, trace::Inputs};
use anyhow::Result;
use std::{collections::HashMap, ops::RangeInclusive, path::Path};

// Key each draw by instruction, original collection index, occurrence and range.
type DrawKey = ((usize, usize, usize), RangeInclusive<usize>);
#[derive(Default)]
pub(in crate::ocd::mrn) struct Recording {
    system: SystemEffects,
    pub inputs: Inputs,
    row: usize,
    pub started: bool,
    ids: Vec<usize>,
    position: (usize, usize, usize),
    draws: HashMap<DrawKey, usize>,
}

impl Recording {
    pub fn reorder(&mut self, indices: &[usize]) {
        self.ids = indices.iter().map(|&i| self.id(i)).collect();
    }
    fn id(&self, index: usize) -> usize {
        self.ids.get(index).copied().unwrap_or(index)
    }
}
impl Effects for Recording {
    fn begin_file(&mut self, step: usize, file: usize) {
        self.started = true;
        self.row = file;
        self.position = (step, self.id(file), 0);
    }
    fn failed(&mut self, step: usize, file: usize) {
        self.inputs.failure = Some((step, file));
    }
    fn sequence(&mut self, index: usize) -> usize {
        self.inputs.rank(self.position.0, self.row, index);
        index
    }
    fn date_result(&mut self, date: Option<(crate::ocd::date::DateSource, chrono::NaiveDate)>) {
        self.inputs.date(self.position.0, self.row, date);
    }
    fn random(&mut self, range: RangeInclusive<usize>) -> usize {
        self.position.2 = self.position.2.saturating_add(1);
        let value = *self
            .draws
            .entry((self.position, range.clone()))
            .or_insert_with(|| self.system.random(range));
        self.inputs.draw(self.position.0, self.row, value);
        value
    }
    fn sha256(&mut self, p: &Path) -> Result<String> {
        let digest = self.system.sha256(p)?;
        self.inputs.hash(self.position.0, self.row, digest.clone());
        Ok(digest)
    }
    fn exif_date(&mut self, p: &Path) -> Option<chrono::NaiveDate> {
        self.system.exif_date(p)
    }
    fn filesystem_date(&mut self, p: &Path) -> Option<chrono::NaiveDate> {
        self.system.filesystem_date(p)
    }
}
