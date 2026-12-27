//! External inputs used while evaluating rules, never filesystem mutations.
use anyhow::{Context, Result};
use rand::Rng;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::ops::RangeInclusive;
use std::path::Path;

pub trait Effects {
    fn begin_file(&mut self, _instruction: usize, _file: usize) {}
    fn exif_date(&mut self, source: &Path) -> Option<chrono::NaiveDate>;
    fn filesystem_date(&mut self, source: &Path) -> Option<chrono::NaiveDate>;
    fn reorder_input(&mut self, filename: &str, indices: &str) -> Result<String>;
    fn random(&mut self, range: RangeInclusive<usize>) -> usize;
    fn sha256(&mut self, source: &Path) -> Result<String>;
}

#[derive(Default)]
pub struct SystemEffects(rand::rngs::ThreadRng);

impl Effects for SystemEffects {
    fn exif_date(&mut self, source: &Path) -> Option<chrono::NaiveDate> {
        crate::ocd::date::exif_date(source)
    }

    fn filesystem_date(&mut self, source: &Path) -> Option<chrono::NaiveDate> {
        crate::ocd::date::metadata_date(source)
    }

    fn reorder_input(&mut self, filename: &str, indices: &str) -> Result<String> {
        crate::ocd::prompt::reorder_input(filename, indices)
    }

    fn random(&mut self, range: RangeInclusive<usize>) -> usize {
        self.0.gen_range(range)
    }

    fn sha256(&mut self, source: &Path) -> Result<String> {
        let mut file = File::open(source)
            .with_context(|| format!("failed to open {} for hashing", source.display()))?;
        let mut digest = Sha256::new();
        std::io::copy(&mut file, &mut digest)
            .with_context(|| format!("failed to hash {}", source.display()))?;
        Ok(format!("{:x}", digest.finalize()))
    }
}
