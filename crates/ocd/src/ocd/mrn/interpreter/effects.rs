//! External inputs used while evaluating rules, never filesystem mutations.
use anyhow::Result;
use std::path::Path;

pub trait Effects {
    fn sha256(&mut self, source: &Path) -> Result<String>;
}

pub struct SystemEffects;

impl Effects for SystemEffects {
    fn sha256(&mut self, source: &Path) -> Result<String> {
        super::super::pattern_match::sha256(source)
    }
}
