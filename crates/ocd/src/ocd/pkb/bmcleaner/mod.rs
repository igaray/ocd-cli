//! `ocd pkb bmcleaner`: adds page titles to untitled links in a Markdown
//! bookmark list.
//!
//! Titles are fetched concurrently with a per-request timeout. A failed fetch
//! is logged and does not stop the run. Output and log are written to temporary
//! files and published only when processing succeeds.
//!
//! `line` classifies and renders the Markdown lines, `title` finds the title of
//! a link, and `paths` validates and prepares the output files.

use crate::ocd::pkb::bmcleaner::line::LINK_PATTERN;
use crate::ocd::pkb::bmcleaner::line::Line;
use crate::ocd::pkb::bmcleaner::line::classify_line;
use crate::ocd::pkb::bmcleaner::line::render_line;
use crate::ocd::pkb::bmcleaner::paths::temporary_file_for;
use crate::ocd::pkb::bmcleaner::paths::validate_destination;
use crate::ocd::pkb::bmcleaner::paths::validate_distinct_paths;
use crate::ocd::pkb::bmcleaner::title::REQUEST_TIMEOUT;
use crate::ocd::pkb::bmcleaner::title::complete_title;
use anyhow::Context;
use anyhow::Result;
use anyhow::anyhow;
use clap::Args;
use futures::StreamExt;
use futures::stream;
use indicatif::ProgressBar;
use regex::Regex;
use reqwest::Client;
use scraper::Selector;
use std::fs::File;
use std::io::BufRead;
use std::io::BufReader;
use std::io::Write;
use std::path::PathBuf;

mod line;
mod paths;
#[cfg(test)]
mod tests;
mod title;

const CONCURRENCY: usize = 32;

#[derive(Clone, Debug, Args)]
pub(crate) struct BookmarkCleanerArgs {
    /// Markdown bookmark file to process.
    pub(crate) input: PathBuf,
    /// Cleaned Markdown output path.
    #[arg(default_value = "output.md")]
    pub(crate) output: PathBuf,
    /// Retrieval error log path.
    #[arg(default_value = "bmcleaner.log")]
    pub(crate) log: PathBuf,
}

pub(crate) fn run(args: &BookmarkCleanerArgs) -> Result<()> {
    validate_distinct_paths(&args.input, &args.output, &args.log)?;
    validate_destination(&args.output)?;
    validate_destination(&args.log)?;

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("failed to start the async runtime")?;
    runtime.block_on(process(args))
}

async fn process(args: &BookmarkCleanerArgs) -> Result<()> {
    let regex = Regex::new(LINK_PATTERN)?;
    let selector =
        Selector::parse("title").map_err(|error| anyhow!("invalid title selector: {error}"))?;
    let client = Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .context("failed to configure the HTTP client")?;
    let input = File::open(&args.input)
        .with_context(|| format!("failed to open {}", args.input.display()))?;
    let raw_lines: Vec<String> = BufReader::new(input)
        .lines()
        .collect::<std::io::Result<_>>()
        .with_context(|| format!("failed to read {}", args.input.display()))?;

    println!("Classifying...");
    let classify_bar = ProgressBar::new(raw_lines.len().try_into()?);
    let lines: Vec<Line> = raw_lines
        .into_iter()
        .enumerate()
        .map(|(index, content)| {
            let line = classify_line(&regex, index, content);
            classify_bar.inc(1);
            line
        })
        .collect();
    classify_bar.finish();

    println!("Processing...");
    let process_bar = ProgressBar::new(lines.len().try_into()?);
    let results = stream::iter(lines.into_iter().map(|line| {
        let client = &client;
        let selector = &selector;
        let process_bar = &process_bar;
        async move {
            let result = complete_title(client, selector, line).await;
            process_bar.inc(1);
            result
        }
    }))
    .buffered(CONCURRENCY)
    .collect::<Vec<_>>()
    .await;
    process_bar.finish();

    let write_output = || format!("failed to write {}", args.output.display());
    let write_log = || format!("failed to write {}", args.log.display());
    let mut output = temporary_file_for(&args.output)?;
    let mut log = temporary_file_for(&args.log)?;
    for (line, error) in results {
        writeln!(output, "{}", render_line(&line)).with_context(write_output)?;
        if let Some(error) = error {
            writeln!(log, "{error}").with_context(write_log)?;
        }
    }
    output.flush().with_context(write_output)?;
    log.flush().with_context(write_log)?;
    log.persist(&args.log).with_context(write_log)?;
    output.persist(&args.output).with_context(write_output)?;
    Ok(())
}
