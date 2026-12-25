//! Mass Re-Name
//!
//! This command implements a small interpreter with a number of shortcuts to
//! common filename manipulation actions.

use crate::ocd::execution::Execution;
use crate::ocd::execution::carry_out;
use crate::ocd::mrn::args::MassRenameArgs;
use crate::ocd::mrn::diagnostics::Diagnostic;
use crate::ocd::mrn::program::Program;
use crate::ocd::options::Speaker;
use crate::ocd::output::Output;
use interpreter::apply_program;

use crate::ocd::plan::Plan;
use anyhow::Result;
use anyhow::anyhow;
use std::io::IsTerminal;

pub mod args;
mod diagnostics;
mod interpreter;
mod lalrpop;
#[cfg(test)]
mod language_tests;
mod listing;
mod name;
mod pattern_match;
mod program;
#[cfg(test)]
mod program_tests;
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

/// Parses a rule string such as `"s l,r s u"` into a program.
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
