//! Time Stamp Sorter
//!
//! This command sorts image files into folders named after a date extracted from the image.

use crate::ocd::date::DateSource;
use crate::ocd::date::IMAGE_EXTENSIONS;
use crate::ocd::execution::Execution;
use crate::ocd::execution::carry_out;
use crate::ocd::mrn::interpreter::{Dates, Interpreter, SystemEffects};
use crate::ocd::options::Speaker;
use crate::ocd::options::Verbosity;
use crate::ocd::output::Output;
use crate::ocd::plan::Plan;
use crate::ocd::selection::{Selection, parse_extension};
use anyhow::Result;
use chrono::NaiveDate;
use clap::Args;
use std::path::Path;
use std::path::PathBuf;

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
    // Creation order needs the same date as the destination. Don't read EXIF
    // twice, or fall back to the default sources over a user's --source.
    let mut dates = std::collections::HashMap::new();
    let mut cache = Dates::default();
    let mut interpreter = Interpreter {
        output,
        effects: &mut SystemEffects::default(),
    };
    let mut lookup =
        |path: &std::path::Path| cache.find(&mut interpreter, path, &sources, None, None);
    let files = config.ordering.ordered(
        &files,
        crate::ocd::options::Mode::Files,
        &config.extensions,
        |path| {
            let date = lookup(path)?;
            dates.insert(path.to_owned(), date);
            Ok(date.map(|(_, day)| day))
        },
    )?;
    Ok(plan_moves(output, &config.traversal.dir, files, |path| {
        dates.remove(path).map_or_else(|| lookup(path), Ok)
    })?
    .with_git(config.git))
}

/// Plan already selected files. Only discovery handles extensions and hidden paths.
fn plan_moves(
    output: &Output,
    dir: &Path,
    files: impl IntoIterator<Item = PathBuf>,
    mut date_of: impl FnMut(&Path) -> Result<Option<(DateSource, NaiveDate)>>,
) -> Result<Plan> {
    let mut plan = Plan::new();
    for file in files {
        let Some((source, date)) = date_of(&file)? else {
            output.skipped(&file, "no date");
            continue;
        };
        let destination = date_directory(dir, date);
        if file.parent() == Some(destination.as_path()) {
            output.skipped(&file, "already sorted");
            continue;
        }
        let destination = destination.join(crate::ocd::files::file_name(&file)?);
        plan.insert(file, destination, Some(source));
    }
    Ok(plan)
}

/// The directory below `dir` that holds the files of `date`.
fn date_directory(dir: &Path, date: NaiveDate) -> PathBuf {
    dir.join(date.to_string())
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

    const SILENT: Output = Output::new(Verbosity::Silent);
    const DATE: NaiveDate = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();

    #[test]
    fn duplicates_keep_the_first_position() {
        use DateSource::{Exif, Filesystem, Path};
        assert_eq!(
            unique_sources(&[Exif, Path, Exif, Filesystem, Path]),
            [Exif, Path, Filesystem]
        );
    }

    /// The planned moves as `(file, directory)`, with every file dated `DATE`.
    fn moves(dir: &str, files: &[&str]) -> Vec<(String, String)> {
        let files = files.iter().map(PathBuf::from);
        let plan = plan_moves(&SILENT, Path::new(dir), files, |_| {
            Ok(Some((DateSource::Exif, DATE)))
        })
        .unwrap();
        plan.changes
            .iter()
            .map(|(src, action)| {
                let file = src.display().to_string();
                (
                    file,
                    action.destination.parent().unwrap().display().to_string(),
                )
            })
            .collect()
    }

    fn pair(file: &str, directory: &str) -> (String, String) {
        (file.to_string(), directory.to_string())
    }

    #[test]
    fn date_directory_is_named_after_the_date() {
        assert_eq!(
            date_directory(Path::new("./photos"), DATE),
            Path::new("./photos/2024-02-29")
        );
    }

    #[test]
    fn images_move_to_the_date_directory_below_the_given_directory() {
        assert_eq!(
            moves("./in", &["./in/a.jpg", "./in/sub/b.png"]),
            [
                pair("./in/a.jpg", "./in/2024-02-29"),
                pair("./in/sub/b.png", "./in/2024-02-29")
            ]
        );
    }

    #[test]
    fn files_without_a_date_are_not_planned() {
        let files = vec![PathBuf::from("./a.jpg")];
        let plan = plan_moves(&SILENT, Path::new("."), files, |_| Ok(None)).unwrap();
        assert!(plan.changes.is_empty());
    }

    #[test]
    fn the_date_source_is_recorded_on_the_move() {
        let files = vec![PathBuf::from("./a.jpg")];
        let plan = plan_moves(&SILENT, Path::new("."), files, |_| {
            Ok(Some((DateSource::Filesystem, DATE)))
        })
        .unwrap();
        assert!(matches!(
            plan.changes.get(Path::new("./a.jpg")),
            Some(crate::ocd::plan::PlannedChange {
                date_source: Some(DateSource::Filesystem),
                ..
            })
        ));
    }

    #[test]
    fn a_failing_date_lookup_stops_planning() {
        let files = vec![PathBuf::from("./a.jpg")];
        let failed = plan_moves(&SILENT, Path::new("."), files, |_| anyhow::bail!("no date"));
        assert!(failed.is_err());
    }
}
