//! Mass Re-Name
//!
//! This command implements a small interpreter with a number of shortcuts to
//! common filename manipulation actions.

use crate::ocd::execution::Execution;
use crate::ocd::execution::Presentation;
use crate::ocd::execution::carry_out;
use crate::ocd::files::rename_file;
use crate::ocd::mrn::args::MassRenameArgs;
use crate::ocd::mrn::program::Instruction;
use crate::ocd::mrn::program::Program;
use crate::ocd::mrn::transform::{
    apply_delete, apply_insert, apply_interactive_reorder, apply_join_camel_case,
    apply_join_kebab_case, apply_join_snake_case, apply_lower_case, apply_replace, apply_sanitize,
    apply_sentence_case, apply_split_camel_case, apply_split_kebab_case, apply_split_snake_case,
    apply_title_case, apply_upper_case,
};
use crate::ocd::options::Speaker;
use crate::ocd::options::Verbosity;
use crate::ocd::plan::Action;
use crate::ocd::plan::Plan;
use anyhow::Result;
use anyhow::anyhow;
use anyhow::bail;
use std::path::Path;
use std::path::PathBuf;

pub mod args;
mod lalrpop;
mod listing;
mod pattern_match;
mod program;
#[cfg(test)]
mod program_tests;
mod transform;
#[cfg(test)]
mod transform_tests;

pub fn run(config: &MassRenameArgs) -> Result<()> {
    if config.verbosity() >= Verbosity::Silent {
        println!("Verbosity: {:?}", config.verbosity());
    }

    // Parse instructions
    let program = parse_program(&config.input)?;
    if config.verbosity() >= Verbosity::Debug {
        println!("{program:#?}");
    }

    // Initialize plan
    let mut plan = create_plan(config)?;

    // Apply intructions
    apply_program(config.verbosity(), &program, &mut plan)?;

    let presentation = (!config.verbosity().is_silent()).then_some(Presentation::Long);
    let options = Execution {
        dry_run: config.dry_run,
        undo: config.undo,
        yes: config.yes,
        verbosity: config.verbosity(),
    };
    carry_out(&plan, presentation, options)
}

/// Parses a rule string such as `"cl,rsu"` into a program.
fn parse_program(input: &str) -> Result<Program> {
    let lexer = crate::ocd::mrn::lalrpop::mrn_lexer::Lexer::new(input);
    let parser = crate::ocd::mrn::lalrpop::mrn_parser::ProgramParser::new();
    // The parse error borrows the input, so it is rendered here.
    let instructions = parser
        .parse(lexer)
        .map_err(|error| anyhow!("invalid rules `{input}`: {error}"))?;
    let program = Program::new(instructions);
    Ok(program)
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
fn apply_program(verbosity: Verbosity, program: &Program, plan: &mut Plan) -> Result<()> {
    for instruction in program.instructions() {
        for (index, (src, action)) in plan.actions.iter_mut().enumerate() {
            if verbosity == Verbosity::Debug {
                println!(
                    "--------------------------------------------------------------------------------"
                );
                println!("Applying");
                println!("    index:       {index}");
                println!("    src:         {}", src.display());
                println!("    action:      {action}");
                println!("    instruction: {instruction}");
            }
            apply_instruction(verbosity, index, src.as_path(), instruction, action)?;
        }
    }
    plan.clean();
    Ok(())
}

fn apply_instruction(
    verbosity: Verbosity,
    index: usize,
    src: &Path,
    instruction: &Instruction,
    action: &mut Action,
) -> Result<()> {
    if let Action::Rename { path } = action {
        let filename = file_stem(path)?;
        let filename = filename.as_str();
        match instruction {
            Instruction::Sanitize => {
                let filename = apply_sanitize(filename);
                set_stem(path, &filename)?;
            }
            Instruction::CaseLower => {
                let filename = apply_lower_case(filename);
                set_stem(path, &filename)?;
            }
            Instruction::CaseUpper => {
                let filename = apply_upper_case(filename);
                set_stem(path, &filename)?;
            }
            Instruction::CaseTitle => {
                let filename = apply_title_case(filename);
                set_stem(path, &filename)?;
            }
            Instruction::CaseSentence => {
                let filename = apply_sentence_case(filename);
                set_stem(path, &filename)?;
            }
            Instruction::JoinCamel => {
                let filename = apply_join_camel_case(filename);
                set_stem(path, &filename)?;
            }
            Instruction::JoinSnake => {
                let filename = apply_join_snake_case(filename);
                set_stem(path, &filename)?;
            }
            Instruction::JoinKebab => {
                let filename = apply_join_kebab_case(filename);
                set_stem(path, &filename)?;
            }
            Instruction::SplitCamel => {
                let filename = apply_split_camel_case(filename);
                set_stem(path, &filename)?;
            }
            Instruction::SplitSnake => {
                let filename = apply_split_snake_case(filename);
                set_stem(path, &filename)?;
            }
            Instruction::SplitKebab => {
                let filename = apply_split_kebab_case(filename);
                set_stem(path, &filename)?;
            }
            Instruction::Replace { pattern, replace } => {
                let filename = apply_replace(filename, pattern, replace);
                set_stem(path, &filename)?;
            }
            Instruction::Insert { position, text } => {
                let filename = apply_insert(filename, text, position);
                set_stem(path, &filename)?;
            }
            Instruction::Delete { from, to } => {
                let filename = apply_delete(filename, *from, to);
                set_stem(path, &filename)?;
            }
            Instruction::PatternMatch {
                match_pattern: pattern,
                replace_pattern: replace,
            } => {
                let filename =
                    pattern_match::apply(verbosity, index, src, filename, pattern, replace)?;
                set_stem(path, &filename)?;
            }
            Instruction::ExtensionAdd(extension) => {
                // `set_extension` panics on a path separator.
                if extension.chars().any(std::path::is_separator) {
                    bail!("{}: `{extension}` is not a plain extension", path.display());
                }
                path.set_extension(extension);
            }
            Instruction::ExtensionRemove => {
                path.set_extension("");
            }
            Instruction::Reorder => {
                let filename = apply_interactive_reorder(filename)?;
                set_stem(path, &filename)?;
            }
        }
    }
    Ok(())
}

/// Gives `path` the new stem `stem`, keeping its directory and extension.
///
/// The result must stay a plain file name in the same directory: a stem that
/// is empty, is `.` or `..`, or contains a path separator is an error, so no
/// rule text can move a file somewhere else. This holds after every
/// instruction, not only at the end of the program.
fn set_stem(path: &mut PathBuf, stem: &str) -> Result<()> {
    let mut renamed = path.clone();
    rename_file(&mut renamed, stem.to_string());
    let plain = !stem.is_empty()
        && !stem.chars().any(std::path::is_separator)
        && renamed.file_name().is_some()
        && renamed.parent() == path.parent();
    if !plain {
        bail!("{}: `{stem}` is not a plain file name", path.display());
    }
    *path = renamed;
    Ok(())
}

/// The file name of `path` without its extension, as text.
fn file_stem(path: &Path) -> Result<String> {
    let stem = path
        .file_stem()
        .ok_or_else(|| anyhow!("{} has no file name", path.display()))?;
    let stem = stem
        .to_str()
        .ok_or_else(|| anyhow!("the name of {} is not valid UTF-8", path.display()))?;
    Ok(stem.to_string())
}
