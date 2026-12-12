//! `ocd pkb dlurl`: command line for the `dlurl` library crate. This file owns
//! only argument parsing and the call into the library.

use clap::Args;
use clap::ValueEnum;
use std::error::Error;
use std::io;
use std::path::PathBuf;
use std::time::Duration;
use url::Url;

#[derive(Clone, Debug, Args)]
pub(crate) struct DlurlArgs {
    /// URL of the webpage to download
    pub(crate) url: Url,

    /// Parent directory for a title-slug/URL-hash folder; existing downloads are never reused
    #[arg(short, long, default_value = ".")]
    pub(crate) output: PathBuf,

    /// Timeout in seconds for each webpage or image request
    #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u64).range(1..))]
    pub(crate) timeout: u64,

    /// User-Agent header sent with webpage and image requests
    #[arg(long, default_value = dlurl::DEFAULT_USER_AGENT)]
    pub(crate) user_agent: String,

    /// Maximum decompressed webpage body size in bytes (default: 10 MiB)
    #[arg(long, default_value_t = 10 * 1024 * 1024, value_parser = clap::value_parser!(u64).range(1..))]
    pub(crate) max_page_bytes: u64,

    /// Maximum decompressed body size per image in bytes (default: 25 MiB)
    #[arg(long, default_value_t = 25 * 1024 * 1024, value_parser = clap::value_parser!(u64).range(1..))]
    pub(crate) max_image_bytes: u64,

    /// Timeout in seconds for rumdl formatting
    #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u64).range(1..))]
    pub(crate) rumdl_timeout: u64,

    /// Select an article automatically, or retain the cleaned full body
    #[arg(long, value_enum, conflicts_with = "content_selector")]
    pub(crate) extract: Option<ExtractMode>,

    /// Select exactly one body element instead of automatic extraction
    #[arg(long, conflicts_with = "extract")]
    pub(crate) content_selector: Option<String>,
}

/// Command-line mirror of [`dlurl::ExtractMode`], which stays free of clap.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum ExtractMode {
    /// Prefer a unique article/main, otherwise warn and retain the body.
    Auto,
    /// Keep all prepared body content, including comments and navigation.
    Full,
}

impl From<ExtractMode> for dlurl::ExtractMode {
    fn from(mode: ExtractMode) -> Self {
        match mode {
            ExtractMode::Auto => Self::Auto,
            ExtractMode::Full => Self::Full,
        }
    }
}

pub(crate) fn run(args: &DlurlArgs) -> Result<(), Box<dyn Error>> {
    let options = dlurl::Options {
        output: &args.output,
        timeout: Duration::from_secs(args.timeout),
        user_agent: &args.user_agent,
        max_page_bytes: args.max_page_bytes,
        max_image_bytes: args.max_image_bytes,
        rumdl_timeout: Duration::from_secs(args.rumdl_timeout),
        extract: args.extract.map(Into::into).unwrap_or_default(),
        content_selector: args.content_selector.as_deref(),
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    // `{:#}` keeps the whole cause chain; `main` prints only the top-level message.
    let markdown_path = runtime
        .block_on(dlurl::run(&args.url, &options))
        .map_err(|error| io::Error::other(format!("{error:#}")))?;
    println!("saved {}", markdown_path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::ocd::cli::Cli;
    use crate::ocd::cli::OcdCommand;
    use crate::ocd::pkb::PkbCommand;
    use clap::Parser;

    use super::DlurlArgs;

    fn parse(extra: &[&str]) -> Result<DlurlArgs, clap::Error> {
        let cli = Cli::try_parse_from(
            ["ocd", "pkb", "dlurl", "https://example.com"]
                .into_iter()
                .chain(extra.iter().copied()),
        )?;
        let OcdCommand::Pkb(args) = cli.command else {
            panic!("expected pkb command");
        };
        let PkbCommand::Dlurl(args) = args.command else {
            panic!("expected dlurl command");
        };
        Ok(args)
    }

    #[test]
    fn cli_defaults() {
        let defaults = parse(&[]).unwrap();
        assert_eq!(defaults.timeout, 30);
        assert_eq!(
            defaults.user_agent,
            "dlurl/0.1 (+https://github.com/) reqwest"
        );
        assert_eq!(defaults.max_page_bytes, 10 * 1024 * 1024);
        assert_eq!(defaults.max_image_bytes, 25 * 1024 * 1024);
        assert_eq!(defaults.rumdl_timeout, 30);
    }

    #[test]
    fn cli_custom_request_options() {
        let custom = parse(&["--timeout", "5", "--user-agent", "archive/1"]).unwrap();
        assert_eq!(custom.timeout, 5);
        assert_eq!(custom.user_agent, "archive/1");
    }

    #[test]
    fn cli_rejects_nonpositive_and_nonnumeric_limits() {
        let flags = [
            "--timeout",
            "--rumdl-timeout",
            "--max-page-bytes",
            "--max-image-bytes",
        ];
        for flag in flags {
            for invalid in ["0", "-1", "abc"] {
                assert!(parse(&[flag, invalid]).is_err(), "{flag} {invalid}");
            }
        }
    }
}
