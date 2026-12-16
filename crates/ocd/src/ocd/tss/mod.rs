//! Time Stamp Sorter
//!
//! This command sorts image files into folders named after a date extracted from the image.

use crate::ocd::date::DateSource;
use crate::ocd::date::exif_date;
use crate::ocd::date::metadata_date;
use crate::ocd::date::path_date;
use crate::ocd::execution::Execution;
use crate::ocd::execution::carry_out;
use crate::ocd::options::Speaker;
use crate::ocd::options::Verbosity;
use crate::ocd::output::Output;
use crate::ocd::plan::Action;
use crate::ocd::plan::Plan;
use anyhow::Context;
use anyhow::Result;
use chrono::NaiveDate;
use clap::Args;
use std::ffi::OsStr;
use std::path::Path;
use std::path::PathBuf;
use walkdir::WalkDir;

/// Arguments to the time stamp sort command.
#[derive(Clone, Debug, Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each bool is an independent command-line flag"
)]
#[command(args_conflicts_with_subcommands = true)]
pub struct TimeStampSortArgs {
    #[arg(action = clap::ArgAction::Count)]
    #[arg(help = r#"Sets the verbosity level.
Default is low, one medium, two high, three or more debug."#)]
    #[arg(short = 'v')]
    verbosity: u8,

    #[arg(help = "Silences all output.")]
    #[arg(long)]
    silent: bool,

    #[arg(default_value = "./")]
    #[arg(help = "Run inside this directory, even if its name starts with a dot.")]
    #[arg(long)]
    #[arg(short = 'd')]
    dir: PathBuf,

    #[arg(help = "Do not effect any changes on the filesystem.")]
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

    #[arg(
        help = "Recurse into subdirectories. Dot-prefixed files and subdirectories are skipped."
    )]
    #[arg(long)]
    #[arg(short = 'r')]
    recurse: bool,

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
    /// A leading dot is optional. Matching ignores ASCII case.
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

/// Walks the directory and plans a move for every regular file that
/// [`plan_moves`] accepts.
fn create_plan(config: &TimeStampSortArgs, output: &Output) -> Result<Plan> {
    let max_depth = if config.recurse { usize::MAX } else { 1 };
    let walker = WalkDir::new(&config.dir)
        .max_depth(max_depth)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|entry| entry.depth() == 0 || !crate::ocd::files::is_hidden(entry.path()));
    let mut files = Vec::new();
    for entry in walker {
        let entry =
            entry.with_context(|| format!("failed to list files in {}", config.dir.display()))?;
        if entry.path().is_file() {
            files.push(entry.into_path());
        }
    }
    let sources = unique_sources(&config.source);
    output.date_sources(&sources);
    Ok(
        plan_moves(output, &config.dir, files, &config.extensions, |path| {
            find_date(path, &sources, output)
        })?
        .with_git(config.git),
    )
}

/// Plans a move below `dir` for each selected image with a date. The walker
/// has already excluded hidden descendants. `date_of`
/// decides where dates come from, so this function does not read the files.
fn plan_moves(
    output: &Output,
    dir: &Path,
    files: impl IntoIterator<Item = PathBuf>,
    extensions: &[impl AsRef<OsStr>],
    date_of: impl Fn(&Path) -> Result<Option<(DateSource, NaiveDate)>>,
) -> Result<Plan> {
    let mut plan = Plan::new();
    for file in files {
        if !is_image(&file, extensions) {
            continue;
        }
        let Some((source, date)) = date_of(&file)? else {
            output.skipped(&file, "no date");
            continue;
        };
        let destination = date_directory(dir, date);
        if file.parent() == Some(destination.as_path()) {
            output.skipped(&file, "already sorted");
            continue;
        }
        plan.insert(
            file,
            Action::Move {
                date_source: Some(source),
                path: destination,
            },
        );
    }
    Ok(plan)
}

/// The directory below `dir` that holds the files of `date`.
fn date_directory(dir: &Path, date: NaiveDate) -> PathBuf {
    dir.join(date.to_string())
}

const IMAGE_EXTENSIONS: [&str; 6] = ["jpg", "jpeg", "tif", "tiff", "webp", "png"];

/// Accept one final extension, with or without its leading dot.
fn parse_extension(value: &str) -> Result<String, String> {
    let ext = value.strip_prefix('.').unwrap_or(value);
    if ext.is_empty() || ext.contains(['.', '/', '\\']) {
        return Err("expected a single extension such as jpg or .jpg".to_string());
    }
    Ok(ext.to_string())
}

/// Match the entire final extension, ignoring ASCII case.
fn is_image(entry: &Path, extensions: &[impl AsRef<OsStr>]) -> bool {
    entry.extension().is_some_and(|ext| {
        extensions
            .iter()
            .any(|candidate| ext.eq_ignore_ascii_case(candidate.as_ref()))
    })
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

/// Stop at the first usable date or error. Missing metadata is not an error.
fn find_date(
    path: &Path,
    sources: &[DateSource],
    output: &Output,
) -> Result<Option<(DateSource, NaiveDate)>> {
    for source in sources {
        let date = match source {
            DateSource::Path => path_date(path)?,
            DateSource::Exif => exif_date(path),
            DateSource::Filesystem => metadata_date(path),
        };
        output.date_lookup(path, *source, date.map(|(_, day)| day));
        if date.is_some() {
            return Ok(date);
        }
    }
    Ok(None)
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
        let plan = plan_moves(&SILENT, Path::new(dir), files, &IMAGE_EXTENSIONS, |_| {
            Ok(Some((DateSource::Exif, DATE)))
        })
        .unwrap();
        plan.actions
            .iter()
            .map(|(src, action)| {
                let file = src.display().to_string();
                (file, action.path().display().to_string())
            })
            .collect()
    }

    fn pair(file: &str, directory: &str) -> (String, String) {
        (file.to_string(), directory.to_string())
    }

    #[test]
    fn image_extensions_are_recognized() {
        for name in ["a.jpg", "a.jpeg", "a.tif", "a.tiff", "a.webp", "a.png"] {
            assert!(is_image(Path::new(name), &IMAGE_EXTENSIONS), "{name}");
        }
        for name in ["a.txt", "a.gif", "jpg", "a.jpg.txt", "a"] {
            assert!(!is_image(Path::new(name), &IMAGE_EXTENSIONS), "{name}");
        }
    }

    #[test]
    fn image_extensions_match_exactly_ignoring_ascii_case() {
        for name in ["a.JPG", "a.Jpeg", "a.TIF", "a.TiFf", "a.WebP", "a.PNG"] {
            assert!(is_image(Path::new(name), &IMAGE_EXTENSIONS), "{name}");
        }
        for name in ["a.xjpg", "a.fakepng", "a.jpg.bak", "a.", ".jpg"] {
            assert!(!is_image(Path::new(name), &IMAGE_EXTENSIONS), "{name}");
        }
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
    fn other_file_types_are_not_planned() {
        assert_eq!(moves(".", &["./notes.txt"]), []);
    }

    #[test]
    fn files_without_a_date_are_not_planned() {
        let files = vec![PathBuf::from("./a.jpg")];
        let plan = plan_moves(&SILENT, Path::new("."), files, &IMAGE_EXTENSIONS, |_| {
            Ok(None)
        })
        .unwrap();
        assert!(plan.actions.is_empty());
    }

    #[test]
    fn the_date_source_is_recorded_on_the_move() {
        let files = vec![PathBuf::from("./a.jpg")];
        let plan = plan_moves(&SILENT, Path::new("."), files, &IMAGE_EXTENSIONS, |_| {
            Ok(Some((DateSource::Filesystem, DATE)))
        })
        .unwrap();
        assert!(matches!(
            plan.actions.get(Path::new("./a.jpg")),
            Some(Action::Move {
                date_source: Some(DateSource::Filesystem),
                ..
            })
        ));
    }

    #[test]
    fn a_failing_date_lookup_stops_planning() {
        let files = vec![PathBuf::from("./a.jpg")];
        let failed = plan_moves(&SILENT, Path::new("."), files, &IMAGE_EXTENSIONS, |_| {
            anyhow::bail!("no date")
        });
        assert!(failed.is_err());
    }
}
