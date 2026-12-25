//! Evaluate MRN rules in instruction order.
use super::name::Name;
use super::pattern_match;
use super::program::{Instruction, Program};
use super::transform::{apply_delete, apply_insert, apply_interactive_reorder, apply_replace};
use crate::ocd::output::Output;
use crate::ocd::plan::{Action, Plan};
use anyhow::Result;
use std::path::{Path, PathBuf};

struct WorkingFile {
    source: PathBuf,
    name: Name,
}

/// Each instruction sees the previous instruction's names, in original source order.
/// Only final names become paths; an intermediate stem may be empty.
pub(super) fn apply_program(
    output: &Output,
    program: &Program,
    mut files: Vec<PathBuf>,
) -> Result<Plan> {
    files.sort();
    files.dedup();
    let mut working = Vec::with_capacity(files.len());
    for source in files {
        working.push(WorkingFile {
            name: Name::of(&source)?,
            source,
        });
    }
    for instruction in program.instructions() {
        for (index, file) in working.iter_mut().enumerate() {
            output.instruction(index, &file.source, || file.name.file_name(), instruction);
            apply_instruction(output, index, &file.source, instruction, &mut file.name)?;
        }
    }
    let mut plan = Plan::new();
    for WorkingFile { source, name } in working {
        let path = name.replace_in(&source)?;
        if path != source {
            plan.insert(source, Action::Rename { path });
        }
    }
    Ok(plan)
}

/// Applies one instruction to the name of the file at `src`.
fn apply_instruction(
    output: &Output,
    index: usize,
    src: &Path,
    instruction: &Instruction,
    name: &mut Name,
) -> Result<()> {
    let stem = name.stem.as_str();
    name.stem = match instruction {
        Instruction::Style(style) => style.apply(stem),
        Instruction::Replace { pattern, replace } => apply_replace(stem, pattern, replace),
        Instruction::Insert { position, text } => apply_insert(stem, text, position),
        Instruction::Delete { from, to } => apply_delete(stem, *from, to),
        Instruction::PatternMatch {
            match_pattern,
            replace_pattern,
        } => pattern_match::apply(output, index, src, stem, match_pattern, replace_pattern)?,
        Instruction::Reorder => apply_interactive_reorder(stem)?,
        Instruction::ExtensionModify(extension) => {
            name.set_extension(extension);
            return Ok(());
        }
        Instruction::ExtensionRemove => {
            name.extension = None;
            return Ok(());
        }
    };
    Ok(())
}
