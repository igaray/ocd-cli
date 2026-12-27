//! Time Stamp Sorter
//!
//! This command sorts image files into folders named after a date extracted from the image.

use crate::ocd::date::DateSource;
use crate::ocd::date::IMAGE_EXTENSIONS;
use crate::ocd::execution::Execution;
use crate::ocd::execution::carry_out;
use crate::ocd::mrn::interpreter::{Dates, Interpreter, SystemEffects};
use crate::ocd::mrn::program::{Instruction, Program};
use crate::ocd::options::Speaker;
use crate::ocd::options::Verbosity;
use crate::ocd::output::Output;
use crate::ocd::plan::Plan;
use crate::ocd::selection::{Selection, parse_extension};
use anyhow::Result;
use clap::Args;

/// Organize dated files, skipping dot-prefixed files and subdirectories.
#[derive(Clone, Debug, Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each bool is an independent command-line flag"
)]
#[command(args_conflicts_with_subcommands = true)]
pub struct TimeStampSortArgs {
    #[command(flatten)]
    ordering: crate::ocd::ordering::SortOptions,
    #[arg(action = clap::ArgAction::Count)]
    #[arg(help = crate::ocd::options::VERBOSITY_HELP)]
    #[arg(short = 'v')]
    verbosity: u8,

    #[arg(help = crate::ocd::options::SILENT_HELP)]
    #[arg(long)]
    silent: bool,

    #[command(flatten)]
    traversal: crate::ocd::selection::Traversal,

    #[arg(help = "Preview the plan without changing the filesystem.")]
    #[arg(long = "dry-run")]
    dry_run: bool,

    #[arg(help = "Create undo script.")]
    #[arg(long)]
    #[arg(short = 'u')]
    undo: bool,

    #[arg(help = "Do not ask for confirmation.")]
    #[arg(long)]
    yes: bool,

    #[arg(help = "Rename files by calling `git mv`.")]
    #[arg(long)]
    git: bool,

    /// Try only these date sources, in order. Repeat or separate with commas.
    /// Duplicates are ignored. Filesystem creation dates from today are skipped.
    #[arg(
        long,
        value_enum,
        value_delimiter = ',',
        default_value = "path,exif,filesystem"
    )]
    source: Vec<DateSource>,

    /// Replace the default extensions. Repeat or separate with commas.
    /// A leading dot is optional. Matching ignores ASCII case. Hidden descendants are skipped.
    #[arg(long, value_delimiter = ',', default_values = IMAGE_EXTENSIONS, value_parser = parse_extension)]
    extensions: Vec<String>,
}

impl Speaker for TimeStampSortArgs {
    fn verbosity(&self) -> Verbosity {
        crate::ocd::options::Verbosity::new(self.silent, self.verbosity)
    }
}

pub fn run(config: &TimeStampSortArgs) -> Result<()> {
    let output = Output::new(config.verbosity());
    let plan = create_plan(config, &output)?;
    let options = Execution {
        dry_run: config.dry_run,
        undo: config.undo,
        yes: config.yes,
    };
    carry_out(&plan, &output, options)
}

/// Select and order candidate images before resolving destinations.
fn create_plan(config: &TimeStampSortArgs, output: &Output) -> Result<Plan> {
    let files = Selection {
        mode: crate::ocd::options::Mode::Files,
        glob: None,
        extensions: &config.extensions,
        skip_hidden: true,
        follow_file_links: true,
    }
    .entries(&config.traversal)?;
    let sources = unique_sources(&config.source);
    output.date_sources(&sources);
    let mut dates = Dates::default();
    let mut effects = SystemEffects::default();
    // Report lookups in the instruction, not twice when sorting by creation.
    let mut ordering = Interpreter {
        output: &Output::new(Verbosity::Silent),
        effects: &mut effects,
    };
    let files = config.ordering.ordered(
        &files,
        crate::ocd::options::Mode::Files,
        &config.extensions,
        |path| {
            Ok(dates
                .find(&mut ordering, path, &sources, None, None)?
                .map(|(_, day)| day))
        },
    )?;
    let program = Program::new(vec![Instruction::DateSort(sources)]);
    let mut interpreter = Interpreter {
        output,
        effects: &mut effects,
    };
    Ok(interpreter
        .evaluate_at(&config.traversal.dir, &program, files, dates)?
        .with_git(config.git))
}

/// Keep the first occurrence of each source, preserving the user's priority.
fn unique_sources(requested: &[DateSource]) -> Vec<DateSource> {
    let mut sources = Vec::new();
    for &source in requested {
        if !sources.contains(&source) {
            sources.push(source);
        }
    }
    sources
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicates_keep_the_first_position() {
        use DateSource::{Exif, Filesystem, Path};
        assert_eq!(
            unique_sources(&[Exif, Path, Exif, Filesystem, Path]),
            [Exif, Path, Filesystem]
        );
    }
}
