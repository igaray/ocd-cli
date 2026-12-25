//! Evaluate MRN rules in instruction order.
use super::name::Name;
use super::pattern_match;
use super::program::{Instruction, Program};
use super::transform::{apply_delete, apply_insert, apply_interactive_reorder, apply_replace};
use crate::ocd::output::Output;
use crate::ocd::plan::{Action, Plan};
use anyhow::Result;
use std::path::Path;

/// Applies every instruction to every file in the plan, then drops the files
/// whose name did not change.
///
/// The instructions work on each file name as text. The new path is built
/// when the whole program has run, so only the final name has to be a valid
/// one; a name may be empty between two instructions.
pub(super) fn apply_program(output: &Output, program: &Program, plan: &mut Plan) -> Result<()> {
    let mut names = Vec::new();
    for (src, action) in &plan.actions {
        if let Action::Rename { .. } = action {
            names.push((src.clone(), Name::of(src)?));
        }
    }
    for instruction in program.instructions() {
        for (index, (src, name)) in names.iter_mut().enumerate() {
            output.instruction(index, src, || name.file_name(), instruction);
            apply_instruction(output, index, src, instruction, name)?;
        }
    }
    for (src, name) in names {
        if name != Name::of(&src)? {
            let path = name.replace_in(&src)?;
            plan.insert(src, Action::Rename { path });
        }
    }
    plan.clean();
    Ok(())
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
