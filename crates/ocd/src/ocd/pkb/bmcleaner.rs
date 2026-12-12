//! `ocd pkb bmcleaner`: adds page titles to untitled links in a Markdown
//! bookmark list.
//!
//! Titles are fetched concurrently with a per-request timeout. A failed fetch
//! is logged and does not stop the run. Output and log are written to temporary
//! files and published only when processing succeeds.

use clap::Args;
use futures::StreamExt;
use futures::stream;
use indicatif::ProgressBar;
use regex::Regex;
use reqwest::Client;
use reqwest::Url;
use scraper::Html;
use scraper::Selector;
use std::error::Error;
use std::fs::File;
use std::io;
use std::io::BufRead;
use std::io::BufReader;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;
use tempfile::NamedTempFile;

const CONCURRENCY: usize = 32;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const LINK_PATTERN: &str = r"^(?P<header> *\- )(?:(?P<bare>https\://.*)|\[\]\((?P<empty>.*)\)|\[(?P<title>.*)\]\((?P<titled>.*)\)|\[\[(?P<reference>.*)\]\[(?P<reference_title>.*)\]\]|(?P<other>.*))$";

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

#[derive(Debug, PartialEq, Eq)]
enum Line {
    Text {
        content: String,
    },
    UntitledLink {
        index: usize,
        header: String,
        link: String,
    },
    TitledLink {
        header: String,
        link: String,
        title: String,
    },
}

pub(crate) fn run(args: &BookmarkCleanerArgs) -> Result<(), Box<dyn Error>> {
    validate_distinct_paths(&args.input, &args.output, &args.log)?;
    validate_destination(&args.output)?;
    validate_destination(&args.log)?;

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(process(args))
}

async fn process(args: &BookmarkCleanerArgs) -> Result<(), Box<dyn Error>> {
    let regex = Regex::new(LINK_PATTERN)?;
    let selector = Selector::parse("title")
        .map_err(|error| io::Error::other(format!("invalid title selector: {error}")))?;
    let client = Client::builder().timeout(REQUEST_TIMEOUT).build()?;
    let input = File::open(&args.input)?;
    let raw_lines: Vec<String> = BufReader::new(input).lines().collect::<Result<_, _>>()?;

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

    let mut output = temporary_file_for(&args.output)?;
    let mut log = temporary_file_for(&args.log)?;
    for (line, error) in results {
        writeln!(output, "{}", render_line(&line))?;
        if let Some(error) = error {
            writeln!(log, "{error}")?;
        }
    }
    output.flush()?;
    log.flush()?;
    log.persist(&args.log)?;
    output.persist(&args.output)?;
    Ok(())
}

fn classify_line(regex: &Regex, index: usize, content: String) -> Line {
    let Some(captures) = regex.captures(&content) else {
        return Line::Text { content };
    };
    let header = captures
        .name("header")
        .map_or("", |value| value.as_str())
        .to_owned();

    if let Some(link) = captures.name("bare").or_else(|| captures.name("empty")) {
        Line::UntitledLink {
            index,
            header,
            link: link.as_str().to_owned(),
        }
    } else if let (Some(title), Some(link)) = (captures.name("title"), captures.name("titled")) {
        Line::TitledLink {
            header,
            link: link.as_str().to_owned(),
            title: title.as_str().to_owned(),
        }
    } else if let (Some(link), Some(title)) =
        (captures.name("reference"), captures.name("reference_title"))
    {
        Line::TitledLink {
            header,
            link: link.as_str().to_owned(),
            title: title.as_str().to_owned(),
        }
    } else {
        Line::Text { content }
    }
}

fn render_line(line: &Line) -> String {
    match line {
        Line::Text { content } => content.clone(),
        Line::UntitledLink { header, link, .. } => {
            format!("{header}[Unknown title]({link})")
        }
        Line::TitledLink {
            header,
            link,
            title,
        } => format!("{header}[{title}]({link})"),
    }
}

async fn complete_title(
    client: &Client,
    selector: &Selector,
    line: Line,
) -> (Line, Option<String>) {
    let Line::UntitledLink {
        index,
        header,
        link,
    } = line
    else {
        return (line, None);
    };

    match get_title(client, selector, &link).await {
        Ok(title) => (
            Line::TitledLink {
                header,
                link,
                title,
            },
            None,
        ),
        Err(error) => {
            let log = format!("{index}: {error}: {link}");
            (
                Line::TitledLink {
                    header,
                    link,
                    title: format!("TITLE UNKNOWN: {error}"),
                },
                Some(log),
            )
        }
    }
}

async fn get_title(client: &Client, selector: &Selector, link: &str) -> Result<String, String> {
    if let Some(title) = shortcut_title(link) {
        return Ok(title.to_owned());
    }

    let response = client
        .get(link)
        .send()
        .await
        .map_err(|error| format!("unable to fetch page: {error}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(status.to_string());
    }
    let body = response
        .text()
        .await
        .map_err(|error| format!("unable to read response body: {error}"))?;
    let document = Html::parse_document(&body);
    document
        .select(selector)
        .next()
        .map(|node| node.inner_html().trim().replace('\n', ""))
        .ok_or_else(|| "No title found".to_owned())
}

fn shortcut_title(link: &str) -> Option<&'static str> {
    let url = Url::parse(link).ok()?;
    if url.scheme() != "https" {
        return None;
    }

    if url.host_str() == Some("news.ycombinator.com") {
        Some("HN")
    } else if matches!(url.host_str(), Some("x.com" | "www.x.com")) {
        Some("X/Twitter")
    } else if url.host_str() == Some("www.reddit.com") {
        Some("Reddit")
    } else {
        None
    }
}

fn validate_distinct_paths(input: &Path, output: &Path, log: &Path) -> io::Result<()> {
    if paths_alias(input, output)? {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "input and output paths must be distinct",
        ));
    }
    if paths_alias(input, log)? {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "input and log paths must be distinct",
        ));
    }
    if paths_alias(output, log)? {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "output and log paths must be distinct",
        ));
    }
    Ok(())
}

fn paths_alias(first: &Path, second: &Path) -> io::Result<bool> {
    if first == second {
        return Ok(true);
    }

    let first_canonical = canonical_if_existing(first)?;
    let second_canonical = canonical_if_existing(second)?;
    match (first_canonical, second_canonical) {
        (Some(first), Some(second)) => return Ok(first == second),
        (Some(_), None) | (None, Some(_)) => return Ok(false),
        (None, None) => {}
    }

    let first_parent = canonical_parent(first)?;
    let second_parent = canonical_parent(second)?;
    if first_parent != second_parent {
        return Ok(false);
    }
    let first_name = first
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path must name a file"))?;
    let second_name = second
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path must name a file"))?;
    if first_name == second_name {
        return Ok(true);
    }
    probe_sibling_aliases(&first_parent, first_name, second_name)
}

fn canonical_parent(path: &Path) -> io::Result<PathBuf> {
    path.parent()
        .unwrap_or_else(|| Path::new("."))
        .canonicalize()
}

fn canonical_if_existing(path: &Path) -> io::Result<Option<PathBuf>> {
    match path.canonicalize() {
        Ok(path) => Ok(Some(path)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn probe_sibling_aliases(
    parent: &Path,
    first_name: &std::ffi::OsStr,
    second_name: &std::ffi::OsStr,
) -> io::Result<bool> {
    let probe = tempfile::tempdir_in(parent).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("unable to create filesystem alias probe in {parent:?}: {error}"),
        )
    })?;
    File::options()
        .write(true)
        .create_new(true)
        .open(probe.path().join(first_name))
        .map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("unable to probe filesystem alias for {first_name:?}: {error}"),
            )
        })?;
    match File::options()
        .write(true)
        .create_new(true)
        .open(probe.path().join(second_name))
    {
        Ok(_) => Ok(false),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(true),
        Err(error) => Err(io::Error::new(
            error.kind(),
            format!("unable to probe filesystem alias for {second_name:?}: {error}"),
        )),
    }
}

fn temporary_file_for(path: &Path) -> io::Result<NamedTempFile> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let temporary = NamedTempFile::new_in(parent)?;
    if let Ok(metadata) = path.metadata() {
        temporary
            .as_file()
            .set_permissions(metadata.permissions())?;
    }
    Ok(temporary)
}

fn validate_destination(path: &Path) -> io::Result<()> {
    match path.symlink_metadata() {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "destination must not be a symbolic link: {}",
                path.display()
            ),
        )),
        Ok(metadata) if !metadata.is_file() => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("destination must be a regular file: {}", path.display()),
        )),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use tempfile::tempdir_in;

    fn regex() -> Regex {
        Regex::new(LINK_PATTERN).unwrap()
    }

    #[test]
    fn classifies_and_renders_markdown() {
        let untitled = classify_line(&regex(), 4, "  - https://example.test".to_owned());
        assert_eq!(
            untitled,
            Line::UntitledLink {
                index: 4,
                header: "  - ".to_owned(),
                link: "https://example.test".to_owned(),
            }
        );
        assert_eq!(
            render_line(&untitled),
            "  - [Unknown title](https://example.test)"
        );

        let titled = classify_line(&regex(), 5, "- [Example](https://example.test)".to_owned());
        assert_eq!(render_line(&titled), "- [Example](https://example.test)");

        let text = classify_line(&regex(), 6, "ordinary text".to_owned());
        assert_eq!(render_line(&text), "ordinary text");
    }

    #[test]
    fn rejects_lexical_and_canonical_path_aliases() {
        let directory = tempdir().unwrap();
        let input = directory.path().join("input.md");
        File::create(&input).unwrap();
        let lexical_alias = directory.path().join(".").join("input.md");
        let log = directory.path().join("log.txt");
        assert!(validate_distinct_paths(&input, &lexical_alias, &log).is_err());
    }

    #[test]
    fn case_alias_validation_follows_destination_filesystem() {
        let directory = tempdir().unwrap();
        let input = directory.path().join("input.md");
        File::create(&input).unwrap();
        let output = directory.path().join("Result.md");
        let log = directory.path().join("result.md");
        let aliases = test_filesystem_aliases(directory.path(), "Result.md", "result.md");
        assert_eq!(
            validate_distinct_paths(&input, &output, &log).is_err(),
            aliases
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn unicode_normalization_alias_validation_follows_destination_filesystem() {
        let directory = tempdir().unwrap();
        let input = directory.path().join("input.md");
        File::create(&input).unwrap();
        let output = directory.path().join("é.md");
        let log = directory.path().join("e\u{301}.md");
        let aliases = test_filesystem_aliases(directory.path(), "é.md", "e\u{301}.md");
        assert_eq!(
            validate_distinct_paths(&input, &output, &log).is_err(),
            aliases
        );
    }

    #[test]
    fn directory_log_destination_leaves_existing_output_unchanged() {
        let directory = tempdir().unwrap();
        let input = directory.path().join("input.md");
        let output = directory.path().join("output.md");
        let log = directory.path().join("log");
        std::fs::write(&input, "- https://x.com/example\n").unwrap();
        std::fs::write(&output, "existing output\n").unwrap();
        std::fs::create_dir(&log).unwrap();

        assert!(
            run(&BookmarkCleanerArgs {
                input,
                output: output.clone(),
                log,
            })
            .is_err()
        );
        assert_eq!(
            std::fs::read_to_string(&output).unwrap(),
            "existing output\n"
        );
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_destinations() {
        use std::os::unix::fs::symlink;

        let directory = tempdir().unwrap();
        let input = directory.path().join("input.md");
        let target = directory.path().join("target.md");
        let output = directory.path().join("output.md");
        let log = directory.path().join("log.md");
        std::fs::write(&input, "text\n").unwrap();
        std::fs::write(&target, "target\n").unwrap();
        symlink(&target, &output).unwrap();

        assert!(run(&BookmarkCleanerArgs { input, output, log }).is_err());
        assert_eq!(std::fs::read_to_string(target).unwrap(), "target\n");

        let dangling = directory.path().join("dangling.md");
        symlink(directory.path().join("missing-target.md"), &dangling).unwrap();
        assert!(validate_destination(&dangling).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_cross_directory_input_symlink_alias_without_modifying_target() {
        use std::os::unix::fs::symlink;

        let directory = tempdir().unwrap();
        let input_directory = directory.path().join("input");
        let output_directory = directory.path().join("output");
        std::fs::create_dir(&input_directory).unwrap();
        std::fs::create_dir(&output_directory).unwrap();
        let output = output_directory.join("bookmarks.md");
        let input = input_directory.join("bookmarks.md");
        let log = output_directory.join("bmcleaner.log");
        std::fs::write(&output, "existing bookmarks\n").unwrap();
        symlink(&output, &input).unwrap();

        assert!(
            run(&BookmarkCleanerArgs {
                input,
                output: output.clone(),
                log,
            })
            .is_err()
        );
        assert_eq!(
            std::fs::read_to_string(output).unwrap(),
            "existing bookmarks\n"
        );
    }

    #[test]
    fn overwrites_existing_regular_files() {
        let directory = tempdir().unwrap();
        let input = directory.path().join("input.md");
        let output = directory.path().join("output.md");
        let log = directory.path().join("log.md");
        std::fs::write(&input, "- https://x.com/example\n").unwrap();
        std::fs::write(&output, "old output\n").unwrap();
        std::fs::write(&log, "old log\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            std::fs::set_permissions(&output, std::fs::Permissions::from_mode(0o640)).unwrap();
        }

        run(&BookmarkCleanerArgs {
            input,
            output: output.clone(),
            log: log.clone(),
        })
        .unwrap();

        assert_eq!(
            std::fs::read_to_string(&output).unwrap(),
            "- [X/Twitter](https://x.com/example)\n"
        );
        assert_eq!(std::fs::read_to_string(log).unwrap(), "");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            assert_eq!(
                std::fs::metadata(&output).unwrap().permissions().mode() & 0o777,
                0o640
            );
        }
    }

    #[test]
    fn shortcuts_include_x_without_public_network_access() {
        assert_eq!(shortcut_title("https://x.com/example"), Some("X/Twitter"));
        assert_eq!(
            shortcut_title("https://news.ycombinator.com/item?id=1"),
            Some("HN")
        );
        assert_eq!(
            shortcut_title("https://www.reddit.com/r/rust"),
            Some("Reddit")
        );
        assert_eq!(shortcut_title("https://x.com.example.test/path"), None);
        assert_eq!(
            shortcut_title("https://news.ycombinator.com.example.test/path"),
            None
        );
        assert_eq!(
            shortcut_title("https://www.reddit.com.example.test/path"),
            None
        );
    }

    #[test]
    fn x_shortcut_processes_without_public_network_access() {
        let directory = tempdir().unwrap();
        let input = directory.path().join("input.md");
        let output = directory.path().join("output.md");
        let log = directory.path().join("bmcleaner.log");
        std::fs::write(&input, "- https://x.com/example\n").unwrap();

        run(&BookmarkCleanerArgs {
            input,
            output: output.clone(),
            log: log.clone(),
        })
        .unwrap();

        assert_eq!(
            std::fs::read_to_string(output).unwrap(),
            "- [X/Twitter](https://x.com/example)\n"
        );
        assert_eq!(std::fs::read_to_string(log).unwrap(), "");
    }

    fn test_filesystem_aliases(parent: &Path, first: &str, second: &str) -> bool {
        let probe = tempdir_in(parent).unwrap();
        File::options()
            .write(true)
            .create_new(true)
            .open(probe.path().join(first))
            .unwrap();
        match File::options()
            .write(true)
            .create_new(true)
            .open(probe.path().join(second))
        {
            Ok(_) => false,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => true,
            Err(error) => panic!("unexpected filesystem probe error: {error}"),
        }
    }
}
