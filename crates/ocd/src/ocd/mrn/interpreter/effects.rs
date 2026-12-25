//! External inputs used while evaluating rules, never filesystem mutations.
use anyhow::{Context, Result};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::path::Path;

pub trait Effects {
    fn sha256(&mut self, source: &Path) -> Result<String>;
}

pub struct SystemEffects;

impl Effects for SystemEffects {
    fn sha256(&mut self, source: &Path) -> Result<String> {
        let mut file = File::open(source)
            .with_context(|| format!("failed to open {} for hashing", source.display()))?;
        let mut digest = Sha256::new();
        std::io::copy(&mut file, &mut digest)
            .with_context(|| format!("failed to hash {}", source.display()))?;
        Ok(format!("{:x}", digest.finalize()))
    }
}
