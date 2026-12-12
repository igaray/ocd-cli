//! URL-to-Markdown archiving with bounded fetching and DOM preparation.
//!
//! `content::PreparedPage` captures metadata before removing non-content markup.
//! Only its prepared body is sent to image discovery and HTML-to-Markdown
//! conversion. Network and storage policies remain independent of DOM cleanup:
//! image fetch failures warn, local writes fail, and rumdl remains mandatory.
//! `extraction` selects a conservative article root; `markdown` protects technical
//! payloads around html2md conversion without changing network/storage policy.
//!
//! Archives use a readable title slug and twelve hex digits of the final URL's
//! SHA-256 hash. Existing paths are never reused: atomic directory reservation
//! adds `-2`, `-3`, etc. See `storage::create_archive_folder` for the complete naming,
//! fallback, collision, concurrency, and failure policy.
//!
//! This file holds only the public options and the pipeline; the `ocd` binary
//! (`ocd pkb dlurl`, crate `ocd-cli`) owns the command line. `fetch` owns the
//! network rules, `download` the image downloads, `storage` the file writes and
//! folder naming, and `format` the rumdl call.

mod cleanup;
mod content;
mod dom;
mod download;
mod extraction;
#[cfg(test)]
mod extraction_tests;
mod fetch;
mod format;
mod images;
mod markdown;
mod metadata;
#[cfg(test)]
mod preparation_tests;
mod storage;

use anyhow::{Context, Result};
use fetch::{ResourceKind, decode_html, fetch};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use storage::{atomic_write, create_archive_folder, slugify};
use url::Url;

pub use extraction::ExtractMode;

/// Default `User-Agent` header for webpage and image requests.
pub const DEFAULT_USER_AGENT: &str = "dlurl/0.1 (+https://github.com/) reqwest";

/// Limits and content selection for one download. Command-line front ends own
/// parsing, defaults, and validation; every limit here must be positive.
#[derive(Clone, Debug)]
pub struct Options<'a> {
    /// Parent directory for the archive folder.
    pub output: &'a Path,
    /// Timeout for each webpage or image request.
    pub timeout: Duration,
    /// `User-Agent` header sent with webpage and image requests.
    pub user_agent: &'a str,
    /// Maximum decompressed webpage body size in bytes.
    pub max_page_bytes: u64,
    /// Maximum decompressed body size per image in bytes.
    pub max_image_bytes: u64,
    /// Timeout for rumdl formatting.
    pub rumdl_timeout: Duration,
    /// Automatic article selection, or the cleaned full body.
    pub extract: ExtractMode,
    /// Select exactly one body element instead of automatic extraction.
    pub content_selector: Option<&'a str>,
}

/// Download `url` into a new archive folder below `options.output`.
/// Returns the path of the saved Markdown file.
///
/// # Errors
///
/// Fails when the page cannot be fetched or is not HTML, when no content can
/// be selected, when the archive cannot be written, or when `rumdl` is missing,
/// fails or times out. A failed image download is a warning, not an error.
#[expect(
    clippy::future_not_send,
    reason = "the parsed page (scraper::Html) is not Send and is kept across the downloads; callers drive this with block_on"
)]
pub async fn run(url: &Url, options: &Options<'_>) -> Result<PathBuf> {
    let client = reqwest::Client::builder()
        .user_agent(options.user_agent)
        .timeout(options.timeout)
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .context("failed to configure HTTP client; check --user-agent and TLS configuration")?;

    let page = fetch(&client, url, ResourceKind::Page, options.max_page_bytes).await?;
    let final_url = page.final_url;
    let html = decode_html(&page.bytes, page.content_type.as_deref());

    let mut prepared = content::PreparedPage::prepare(&html, &final_url)?;
    prepared.select_content(options.extract, options.content_selector)?;
    for warning in &prepared.warnings {
        eprintln!("warning: {warning}");
    }
    let frontmatter = prepared.metadata.frontmatter(url, &final_url)?;
    let folder =
        create_archive_folder(options.output, &prepared.metadata.title, &final_url).await?;

    let markdown_name = format!("{}.md", slugify(&prepared.metadata.title));
    let images = prepared.images()?;
    let image_map =
        download::download_images(&client, &folder, images, options.max_image_bytes).await?;
    prepared.rewrite_images(&image_map)?;
    let markdown = format!("{frontmatter}{}", markdown::convert(&prepared.html()?)?);

    let markdown_path = folder.join(markdown_name);
    atomic_write(&markdown_path, markdown.as_bytes()).await?;

    format::run_rumdl(&markdown_path, options.rumdl_timeout).await?;
    Ok(markdown_path)
}
