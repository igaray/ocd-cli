//! Mass Re-Name
//!
//! This command implements a small interpreter with a number of shortcuts to
//! common filename manipulation actions.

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
use std::path::Path;

pub mod args;
mod lalrpop;
mod listing;
mod pattern_match;
mod program;
mod transform;
#[cfg(test)]
mod transform_tests;

pub fn run(config: &MassRenameArgs) -> Result<()> {
    if config.verbosity() >= Verbosity::Silent {
        println!("Verbosity: {:?}", config.verbosity());
    }

    // Parse instructions
    let program = parse_with_lalrpop(config)?;
    if config.verbosity() >= Verbosity::Debug {
        println!("{program:#?}");
    }

    // Initialize plan
    let mut plan = create_plan(config)?;

    // Apply intructions
    apply_program(config, &program, &mut plan)?;
    if !config.verbosity().is_silent() {
        print!("{}", plan.render_long());
    }

    // Maybe create undo script
    if !config.dry_run && config.undo {
        if !config.verbosity().is_silent() {
            println!("Creating undo script.");
        }
        crate::ocd::files::write_undo_script(&plan.undo_script()?)?;
    }

    // Skip if dry run, execute unconditionally or ask for confirmation
    if !config.dry_run && (config.yes || crate::ocd::prompt::user_confirm()) {
        plan.execute()?;
    }
    Ok(())
}

fn parse_with_lalrpop(config: &MassRenameArgs) -> Result<Program> {
    let lexer = crate::ocd::mrn::lalrpop::mrn_lexer::Lexer::new(&config.input);
    let parser = crate::ocd::mrn::lalrpop::mrn_parser::ProgramParser::new();
    // The parse error borrows the input, so it is rendered here.
    let instructions = parser
        .parse(lexer)
        .map_err(|error| anyhow!("invalid rules `{}`: {error}", config.input))?;
    let program = Program::new(instructions);
    Ok(program)
}

fn create_plan(config: &MassRenameArgs) -> Result<Plan> {
    let files = listing::entries(config)?;
    Ok(Plan::new().with_git(config.git).with_files(files))
}

fn apply_program(config: &MassRenameArgs, program: &Program, plan: &mut Plan) -> Result<()> {
    for instruction in program.instructions() {
        for (index, (src, action)) in plan.actions.iter_mut().enumerate() {
            if config.verbosity() == Verbosity::Debug {
                println!(
                    "--------------------------------------------------------------------------------"
                );
                println!("Applying");
                println!("    index:       {index}");
                println!("    src:         {}", src.display());
                println!("    action:      {action}");
                println!("    instruction: {instruction}");
            }
            apply_instruction(config, index, src.as_path(), instruction, action)?;
        }
    }
    plan.clean();
    Ok(())
}

fn apply_instruction(
    config: &MassRenameArgs,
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
                rename_file(path, filename);
            }
            Instruction::CaseLower => {
                let filename = apply_lower_case(filename);
                rename_file(path, filename);
            }
            Instruction::CaseUpper => {
                let filename = apply_upper_case(filename);
                rename_file(path, filename);
            }
            Instruction::CaseTitle => {
                let filename = apply_title_case(filename);
                rename_file(path, filename);
            }
            Instruction::CaseSentence => {
                let filename = apply_sentence_case(filename);
                rename_file(path, filename);
            }
            Instruction::JoinCamel => {
                let filename = apply_join_camel_case(filename);
                rename_file(path, filename);
            }
            Instruction::JoinSnake => {
                let filename = apply_join_snake_case(filename);
                rename_file(path, filename);
            }
            Instruction::JoinKebab => {
                let filename = apply_join_kebab_case(filename);
                rename_file(path, filename);
            }
            Instruction::SplitCamel => {
                let filename = apply_split_camel_case(filename);
                rename_file(path, filename);
            }
            Instruction::SplitSnake => {
                let filename = apply_split_snake_case(filename);
                rename_file(path, filename);
            }
            Instruction::SplitKebab => {
                let filename = apply_split_kebab_case(filename);
                rename_file(path, filename);
            }
            Instruction::Replace { pattern, replace } => {
                let filename = apply_replace(filename, pattern, replace);
                rename_file(path, filename);
            }
            Instruction::Insert { position, text } => {
                let filename = apply_insert(filename, text, position);
                rename_file(path, filename);
            }
            Instruction::Delete { from, to } => {
                let filename = apply_delete(filename, *from, to);
                rename_file(path, filename);
            }
            Instruction::PatternMatch {
                match_pattern: pattern,
                replace_pattern: replace,
            } => {
                let filename =
                    pattern_match::apply(config, index, src, filename, pattern, replace)?;
                rename_file(path, filename);
            }
            Instruction::ExtensionAdd(extension) => {
                path.set_extension(extension);
            }
            Instruction::ExtensionRemove => {
                path.set_extension("");
            }
            Instruction::Reorder => {
                let filename = apply_interactive_reorder(filename)?;
                rename_file(path, filename);
            }
        }
    }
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
