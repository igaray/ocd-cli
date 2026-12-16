//! The `p '<match>' '<replace>'` instruction of `mrn`.
//!
//! Both sides are literal text and groups in braces (`braces`). The match
//! side has florbs (`{A}`, `{N}`, `{X}`, `{D}`); a [`MatchPattern`] is its
//! compiled form. The replace side has florb numbers and generators
//! (`replace_pattern`). Both are parsed once, while the rules are parsed.

use crate::ocd::mrn::pattern_match::match_pattern::MatchPattern;
use crate::ocd::mrn::program::ReplacePattern;
use crate::ocd::mrn::program::ReplacePatternComponent;
use crate::ocd::options::Verbosity;
use anyhow::Context;
use anyhow::Result;
use anyhow::anyhow;
use anyhow::bail;
use rand::distributions::Distribution;
use rand::distributions::Uniform;
use std::path::Path;
use std::process::Command;

pub mod braces;
pub mod match_pattern;
pub mod replace_pattern;

/// The name that the pattern match instruction gives `filename`.
///
/// The match pattern must match the whole of `filename`. When it does not,
/// the instruction does not apply to this file and the name is returned
/// unchanged.
pub fn apply(
    verbosity: Verbosity,
    index: usize,
    src: &Path,
    filename: &str,
    match_pattern: &MatchPattern,
    replace_pattern: &ReplacePattern,
) -> Result<String> {
    let Some(florb_matches) = match_pattern
        .captures(filename)
        .with_context(|| format!("failed to match {}", src.display()))?
    else {
        if verbosity == Verbosity::Debug {
            println!("    Pattern {match_pattern:?} does not match {filename:?}: name kept");
        }
        return Ok(filename.to_string());
    };
    if verbosity == Verbosity::Debug {
        println!("    Pattern match instruction debug information:");
        println!("        filename:        {filename:?}");
        println!("        match_pattern:   {match_pattern:?}");
        println!("        replace_pattern: {replace_pattern:?}");
        println!("        florb matches:   {florb_matches:?}");
    }

    let mut new_filename = String::new();
    for rpc in &replace_pattern.components {
        match rpc {
            ReplacePatternComponent::Florb(index) => {
                // Parsing checked the number against the match pattern.
                let florb_match = index
                    .checked_sub(1)
                    .and_then(|position| florb_matches.get(position))
                    .ok_or_else(|| anyhow!("the match pattern has no florb {{{index}}}"))?;
                new_filename.push_str(florb_match);
            }
            ReplacePatternComponent::Literal(literal) => {
                new_filename.push_str(literal.as_str());
            }
            ReplacePatternComponent::ShaGenerator => {
                new_filename.push_str(&sha256(src)?);
            }
            ReplacePatternComponent::RandomNumberGenerator {
                start,
                end,
                padding,
            } => {
                // Parsing checked that the range is not empty.
                let between = Uniform::new_inclusive(start, end);
                let mut rng = rand::thread_rng();
                let n: usize = between.sample(&mut rng);
                let num = format!("{n:0padding$}");
                new_filename.push_str(num.as_str());
            }
            ReplacePatternComponent::SequentialNumberGenerator {
                start,
                step,
                padding,
            } => {
                let number = index
                    .checked_mul(*step)
                    .and_then(|offset| start.checked_add(offset))
                    .ok_or_else(|| anyhow!("sequence number is too large"))?;
                let num = format!("{number:0padding$}");
                new_filename.push_str(num.as_str());
            }
        }
    }
    Ok(new_filename)
}

/// The SHA-256 digest of the file at `path`, computed by `sha256sum`.
fn sha256(path: &Path) -> Result<String> {
    let output = Command::new("sha256sum")
        .arg(path)
        .output()
        .context("failed to run `sha256sum`; ensure it is on PATH")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!(
            "`sha256sum {}` failed ({}): {}",
            path.display(),
            output.status,
            stderr.trim()
        );
    }
    Ok(sha_digest(&output.stdout)?.to_string())
}

/// The 64 hexadecimal digits that start the output of `sha256sum`.
fn sha_digest(stdout: &[u8]) -> Result<&str> {
    stdout
        .get(..64)
        .and_then(|digest| std::str::from_utf8(digest).ok())
        .ok_or_else(|| anyhow!("unexpected output from `sha256sum`"))
}

#[cfg(test)]
mod tests;
