//! Mass Re-Name
//!
//! This command implements a small interpreter with a number of shortcuts to
//! common filename manipulation actions.

use crate::ocd::date::{DEFAULT_SOURCES, IMAGE_EXTENSIONS};
use crate::ocd::execution::{self, carry_out};
use crate::ocd::mrn::args::MassRenameArgs;
use crate::ocd::mrn::diagnostics::Diagnostic;
use crate::ocd::mrn::program::Program;
use crate::ocd::output::Output;
use interpreter::{Interpreter, SystemEffects};

use anyhow::Result;
use anyhow::anyhow;
use std::io::IsTerminal;

pub mod args;
mod diagnostics;
mod history;
pub(super) mod interpreter;
mod lalrpop;
#[cfg(test)]
mod language_tests;
mod name;
mod pattern_match;
pub(super) mod program;
#[cfg(test)]
mod program_tests;
mod style;
mod transform;
mod tui;
use std::path::{Path, PathBuf};
#[cfg(test)]
mod transform_tests;

pub fn run(config: &MassRenameArgs) -> Result<()> {
    if !config.noui && !config.batch {
        return tui::run(config);
    }
    let input = config
        .input
        .as_deref()
        .ok_or_else(|| anyhow!("batch mode requires a program"))?;
    let program = parse_program(input).map_err(|d| anyhow!(d.render(input, color_on_stderr())))?;
    validate(config, &program)?;
    let output = Output::new(config.output.verbosity());
    output.program(&program);
    let mut system = SystemEffects::default();
    let mut recording = interpreter::recording::Recording::default();
    let capture = config.history.enabled();
    let mut interpreter = Interpreter {
        output: &output,
        effects: if capture { &mut recording } else { &mut system },
    };
    let mut dates = interpreter::Dates::default();
    let files = discover(config, &mut interpreter, &mut dates)?;
    let options = config.execution.options();
    if !capture {
        let plan = interpreter
            .evaluate_at(root(config), &program, files, dates)?
            .with_git(config.execution.git);
        return carry_out(&plan, &output, options);
    }
    let plan = interpreter
        .evaluate_at(root(config), &program, files.clone(), dates)?
        .with_git(config.execution.git);
    if !execution::approved(&plan, &output, options)? {
        return Ok(());
    }
    let run = history::Run {
        config,
        text: input,
        program: &program,
        plan: &plan,
        files: &files,
        inputs: &recording.inputs,
        edits: None,
        excluded: &|_| false,
    };
    let pending = run.begin();
    let result = (!options.dry_run).then(|| {
        crate::ocd::preflight::check(&plan)
            .and_then(|()| {
                if options.undo && !plan.changes.is_empty() {
                    execution::undo_is_possible(&plan)
                } else {
                    Ok(())
                }
            })
            .map_or_else(execution::Outcome::blocked, |()| {
                execution::execute_checked(&plan, options.undo, |_| Ok(()))
            })
    });
    history::finish(pending, result.as_ref());
    result.map_or(Ok(()), |o| o.report(&output))
}

fn validate(config: &MassRenameArgs, program: &Program) -> Result<()> {
    if !matches!(config.mode, crate::ocd::options::Mode::Files) {
        if program
            .instructions()
            .iter()
            .any(|op| matches!(op, program::Instruction::DateSort(_)))
        {
            anyhow::bail!("date sorting (`tss`) requires --mode files");
        }
        if !config.extensions.is_empty() {
            anyhow::bail!("--extensions requires --mode files");
        }
    }
    Ok(())
}

fn discover(
    config: &MassRenameArgs,
    interpreter: &mut Interpreter<'_>,
    dates: &mut interpreter::Dates,
) -> Result<Vec<PathBuf>> {
    let mut files = crate::ocd::selection::Selection {
        mode: config.mode,
        glob: config.glob.as_deref(),
        extensions: &config.extensions,
        skip_hidden: false,
        follow_file_links: false,
    }
    .entries(&config.traversal)?;
    config.history.protect_sources(&mut files);
    order(config, &files, interpreter, dates)
}

fn order(
    config: &MassRenameArgs,
    files: &[PathBuf],
    interpreter: &mut Interpreter<'_>,
    dates: &mut interpreter::Dates,
) -> Result<Vec<PathBuf>> {
    config
        .ordering
        .ordered(files, config.mode, &IMAGE_EXTENSIONS, |path| {
            Ok(dates
                .find(interpreter, path, &DEFAULT_SOURCES, None, None)?
                .map(|(_, day)| day))
        })
}

fn root(config: &MassRenameArgs) -> &Path {
    // glob drops a leading "./" from relative results. Use the same spelling
    // for destinations so an already sorted file stays a no-op.
    let root = config.traversal.dir.as_path();
    if config.glob.is_some() {
        root.strip_prefix(".").unwrap_or(root)
    } else {
        root
    }
}

/// Parses a rule string such as `"s l,r s u"` into a program.
fn parse_program(input: &str) -> Result<Program, Diagnostic> {
    let lexer = crate::ocd::mrn::lalrpop::mrn_lexer::Lexer::new(input);
    let parser = crate::ocd::mrn::lalrpop::mrn_parser::ProgramParser::new();
    match parser.parse(lexer) {
        Ok(instructions) => Ok(Program::parsed(input, instructions)),
        Err(error) => Err(Diagnostic::of(input, error)),
    }
}

/// Whether reports on standard error may use colors: it is a terminal, and
/// `NO_COLOR` is not set.
fn color_on_stderr() -> bool {
    std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none()
}
