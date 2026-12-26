//! Evaluate MRN rules in instruction order.
use super::name::Name;
use super::pattern_match;
use super::program::{Instruction, Program};
use super::transform::{apply_delete, apply_insert, apply_interactive_reorder, apply_replace};
use crate::ocd::output::Output;
use crate::ocd::plan::{Action, Plan};
use anyhow::Result;
use std::path::PathBuf;
mod effects;
pub(super) use effects::{Effects, SystemEffects};

pub(super) struct WorkingFile {
    pub source: PathBuf,
    pub name: Name,
    pub digest: Option<String>,
}

impl WorkingFile {
    /// A fresh working file per evaluation keeps the digest local to that run.
    pub fn digest(&mut self, effects: &mut dyn Effects) -> Result<&str> {
        if let Some(ref digest) = self.digest {
            return Ok(digest);
        }
        Ok(self.digest.insert(effects.sha256(&self.source)?))
    }
}

pub(super) struct Interpreter<'a> {
    pub output: &'a Output,
    pub effects: &'a mut dyn Effects,
}

impl Interpreter<'_> {
    /// Each instruction sees the previous instruction's names, in original source order.
    /// Only final names become paths; an intermediate stem may be empty.
    pub(super) fn evaluate(&mut self, program: &Program, mut files: Vec<PathBuf>) -> Result<Plan> {
        files.sort();
        files.dedup();
        let mut working = Vec::with_capacity(files.len());
        for source in files {
            working.push(WorkingFile {
                name: Name::of(&source)?,
                digest: None,
                source,
            });
        }
        for instruction in program.instructions() {
            let mut matched = 0;
            for (index, file) in working.iter_mut().enumerate() {
                self.output
                    .instruction(index, &file.source, || file.name.file_name(), instruction);
                self.apply_instruction(&mut matched, instruction, file)?;
            }
        }
        let mut plan = Plan::new();
        for WorkingFile { source, name, .. } in working {
            let path = name.replace_in(&source)?;
            if path != source {
                plan.insert(source, Action::Rename { path });
            }
        }
        Ok(plan)
    }

    fn apply_instruction(
        &mut self,
        matched: &mut usize,
        instruction: &Instruction,
        file: &mut WorkingFile,
    ) -> Result<()> {
        let name = &mut file.name;
        let stem = name.stem.as_str();
        let updated = match instruction {
            Instruction::Style(style) => style.apply(stem),
            Instruction::Replace { pattern, replace } => apply_replace(stem, pattern, replace),
            Instruction::Insert { position, text } => apply_insert(stem, text, position),
            Instruction::Delete { from, to } => apply_delete(stem, *from, to),
            Instruction::PatternMatch {
                match_pattern,
                replace_pattern,
            } => {
                let Some(updated) =
                    pattern_match::apply(self, *matched, file, match_pattern, replace_pattern)?
                else {
                    return Ok(());
                };
                *matched = matched
                    .checked_add(1)
                    .ok_or_else(|| anyhow::anyhow!("too many pattern matches"))?;
                updated
            }
            Instruction::Reorder => apply_interactive_reorder(stem, self.effects)?,
            Instruction::ExtensionModify(extension) => {
                name.set_extension(extension);
                return Ok(());
            }
            Instruction::ExtensionRemove => {
                name.extension = None;
                return Ok(());
            }
        };
        file.name.stem = updated;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
