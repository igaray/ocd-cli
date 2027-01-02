//! The `p '<match>' '<replace>'` instruction of `mrn`.
//!
//! Both sides are literal text and groups in braces (`braces`). The match
//! side has florbs (`{A}`, `{N}`, `{T}`, `{X}`, `{D}`); a [`MatchPattern`] is its
//! compiled form. The replace side has florb numbers and generators
//! (`replace_pattern`). Both are parsed once, while the rules are parsed.

use super::interpreter::{Interpreter, WorkingFile};
use crate::ocd::mrn::pattern_match::match_pattern::MatchPattern;
use crate::ocd::mrn::program::ReplacePattern;
use crate::ocd::mrn::program::ReplacePatternComponent;
use anyhow::Context;
use anyhow::Result;
use anyhow::anyhow;

pub mod braces;
pub mod match_pattern;
pub mod replace_pattern;

/// None means no match. An identity substitution is still a match.
pub fn apply(
    interpreter: &mut Interpreter<'_>,
    index: usize,
    file: &mut WorkingFile,
    match_pattern: &MatchPattern,
    replace_pattern: &ReplacePattern,
) -> Result<Option<String>> {
    let filename = file
        .name
        .as_ref()
        .ok_or_else(|| anyhow!("missing working name"))?
        .stem
        .as_str();
    let captures = match_pattern
        .captures(filename)
        .with_context(|| format!("failed to match {}", file.source.display()))?;
    interpreter.output.pattern(
        filename,
        match_pattern,
        replace_pattern,
        captures.as_deref(),
    );
    let Some(florb_matches) = captures else {
        return Ok(None);
    };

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
                new_filename.push_str(file.digest(interpreter.effects)?);
            }
            ReplacePatternComponent::RandomNumberGenerator {
                start,
                end,
                padding,
            } => {
                // Parsing checked that the range is not empty.
                let n = interpreter.effects.random(*start..=*end);
                let num = format!("{n:0padding$}");
                new_filename.push_str(num.as_str());
            }
            ReplacePatternComponent::SequentialNumberGenerator {
                start,
                step,
                padding,
            } => {
                let number = interpreter
                    .effects
                    .sequence(index)
                    .checked_mul(*step)
                    .and_then(|offset| start.checked_add(offset))
                    .ok_or_else(|| anyhow!("sequence number is too large"))?;
                let num = format!("{number:0padding$}");
                new_filename.push_str(num.as_str());
            }
        }
    }
    Ok(Some(new_filename))
}

#[cfg(test)]
mod tests;
