//! Mass Re-Name
//!
//! This command implements a small interpreter with a number of shortcuts to
//! common filename manipulation actions.

use crate::ocd::execution::Execution;
use crate::ocd::execution::carry_out;
use crate::ocd::mrn::args::MassRenameArgs;
use crate::ocd::mrn::diagnostics::Diagnostic;
use crate::ocd::mrn::name::Name;
use crate::ocd::mrn::program::Instruction;
use crate::ocd::mrn::program::Program;
use crate::ocd::mrn::transform::{
    apply_delete, apply_insert, apply_interactive_reorder, apply_join_camel_case,
    apply_join_kebab_case, apply_join_snake_case, apply_lower_case, apply_replace, apply_sanitize,
    apply_sentence_case, apply_split_camel_case, apply_split_kebab_case, apply_split_snake_case,
    apply_title_case, apply_upper_case,
};
use crate::ocd::options::Speaker;
use crate::ocd::output::Output;
use crate::ocd::plan::Action;
use crate::ocd::plan::Plan;
use anyhow::Result;
use anyhow::anyhow;
use std::io::IsTerminal;
use std::path::Path;

pub mod args;
mod diagnostics;
mod lalrpop;
#[cfg(test)]
mod language_tests;
mod listing;
mod name;
mod pattern_match;
mod program;
#[cfg(test)]
mod program_tests;
#[cfg(test)]
#[allow(dead_code)] // Expose to tests until the grammar is connected.
mod style;
mod transform;
#[cfg(test)]
mod transform_tests;

pub fn run(config: &MassRenameArgs) -> Result<()> {
    // Parse instructions
    let program = parse_program(&config.input)
        .map_err(|diagnostic| anyhow!(diagnostic.render(&config.input, color_on_stderr())))?;
    let output = Output::new(config.verbosity());
    output.program(&program);

    // Initialize plan
    let mut plan = create_plan(config)?;

    apply_program(&output, &program, &mut plan)?;
    let options = Execution {
        dry_run: config.dry_run,
        undo: config.undo,
        yes: config.yes,
    };
    carry_out(&plan, &output, options)
}

/// Parses a rule string such as `"cl,r s u"` into a program.
fn parse_program(input: &str) -> Result<Program, Diagnostic> {
    let lexer = crate::ocd::mrn::lalrpop::mrn_lexer::Lexer::new(input);
    let parser = crate::ocd::mrn::lalrpop::mrn_parser::ProgramParser::new();
    match parser.parse(lexer) {
        Ok(instructions) => Ok(Program::new(instructions)),
        Err(error) => Err(Diagnostic::of(input, error)),
    }
}

/// Whether reports on standard error may use colors: it is a terminal, and
/// `NO_COLOR` is not set.
fn color_on_stderr() -> bool {
    std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none()
}

fn create_plan(config: &MassRenameArgs) -> Result<Plan> {
    let files = listing::entries(
        &config.dir,
        config.glob.as_deref(),
        config.mode,
        config.recurse,
    )?;
    Ok(Plan::new().with_git(config.git).with_files(files))
}

/// Applies every instruction to every file in the plan, then drops the files
/// whose name did not change.
///
/// The instructions work on each file name as text. The new path is built
/// when the whole program has run, so only the final name has to be a valid
/// one; a name may be empty between two instructions.
fn apply_program(output: &Output, program: &Program, plan: &mut Plan) -> Result<()> {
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
        Instruction::Sanitize => apply_sanitize(stem),
        Instruction::CaseLower => apply_lower_case(stem),
        Instruction::CaseUpper => apply_upper_case(stem),
        Instruction::CaseTitle => apply_title_case(stem),
        Instruction::CaseSentence => apply_sentence_case(stem),
        Instruction::JoinCamel => apply_join_camel_case(stem),
        Instruction::JoinSnake => apply_join_snake_case(stem),
        Instruction::JoinKebab => apply_join_kebab_case(stem),
        Instruction::SplitCamel => apply_split_camel_case(stem),
        Instruction::SplitSnake => apply_split_snake_case(stem),
        Instruction::SplitKebab => apply_split_kebab_case(stem),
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
