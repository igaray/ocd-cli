//! Concurrent image downloads into the archive folder.
//!
//! A fetch failure is a warning and the image keeps its remote URL. A storage
//! failure is an error: it stops new downloads and is returned to the caller.

use crate::content::ImageSource;
use crate::fetch::{ResourceKind, fetch, media_type};
use crate::storage::{atomic_write, sanitize_file_component};
use anyhow::{Context, Result};
use futures::{StreamExt, stream};
use std::{
    collections::HashMap,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
use url::Url;

/// Image downloads that run at the same time.
const CONCURRENCY: usize = 8;

enum ImageOutcome {
    Downloaded { src: String, file_name: String },
    Failed,
    Skipped,
}

/// Download every image into `folder`. Returns each downloaded image's `src`
/// with its local file name. Counts and an incomplete-archive warning go to stderr.
pub async fn download_images(
    client: &reqwest::Client,
    folder: &Path,
    images: Vec<ImageSource>,
    max_bytes: u64,
) -> Result<HashMap<String, String>> {
    let total = images.len();
    let storage_failed = AtomicBool::new(false);
    let mut downloads = stream::iter(images.into_iter().enumerate())
        .map(|(index, image)| {
            download_one(client, folder, index, image, max_bytes, &storage_failed)
        })
        .buffer_unordered(CONCURRENCY);

    let mut replacements = HashMap::new();
    let mut failed: usize = 0;
    let mut skipped: usize = 0;
    let mut storage_error = None;
    // Drain in-flight writes so they can clean up temporary files before returning.
    while let Some(result) = downloads.next().await {
        match result {
            Ok(ImageOutcome::Downloaded { src, file_name }) => {
                replacements.insert(src, file_name);
            }
            Ok(ImageOutcome::Failed) => failed = failed.saturating_add(1),
            Ok(ImageOutcome::Skipped) => skipped = skipped.saturating_add(1),
            Err(error) => {
                failed = failed.saturating_add(1);
                storage_error.get_or_insert(error);
            }
        }
    }
    eprintln!(
        "images: {} downloaded, {failed} failed, {skipped} skipped ({total} discovered)",
        replacements.len()
    );
    if let Some(error) = storage_error {
        return Err(error);
    }
    if failed > 0 {
        eprintln!("warning: archive is incomplete; failed image links were not localized");
    }
    Ok(replacements)
}

/// Fetch and save one image. Only a storage failure is an `Err`, and it sets
/// `storage_failed` so that images not yet started are skipped.
async fn download_one(
    client: &reqwest::Client,
    folder: &Path,
    index: usize,
    image: ImageSource,
    max_bytes: u64,
    storage_failed: &AtomicBool,
) -> Result<ImageOutcome> {
    // Stop scheduling fetches after a write failure, but drain in-flight writes.
    if storage_failed.load(Ordering::Relaxed) {
        return Ok(ImageOutcome::Skipped);
    }
    let url = &image.url;
    // Only fetch errors are optional. Filesystem errors must abort the archive.
    let fetched = match fetch(client, url, ResourceKind::Image, max_bytes).await {
        Ok(fetched) => fetched,
        Err(error) => {
            // The error already names the image URL and the attempt.
            eprintln!("warning: {error:#}");
            return Ok(ImageOutcome::Failed);
        }
    };
    let file_name = image_file_name(index, &fetched.final_url, fetched.content_type.as_deref());
    if let Err(error) = atomic_write(&folder.join(&file_name), &fetched.bytes).await {
        storage_failed.store(true, Ordering::Relaxed);
        return Err(error).with_context(|| format!("failed to save image from {url}"));
    }
    Ok(ImageOutcome::Downloaded {
        src: image.src,
        file_name,
    })
}

/// `NNN-<sanitized last path segment>`, with an extension from the Content-Type
/// when the URL has none. `NNN` is the one-based position, so names are unique.
fn image_file_name(index: usize, url: &Url, content_type: Option<&str>) -> String {
    let raw_name = url
        .path_segments()
        .and_then(|mut segments| segments.next_back())
        .filter(|s| !s.is_empty())
        .unwrap_or("image");

    let mut name = sanitize_file_component(raw_name);
    if name.is_empty() || name == "." || name == ".." {
        name = "image".to_string();
    }

    if Path::new(&name).extension().is_none()
        && let Some(ext) = extension_from_content_type(content_type)
    {
        name.push('.');
        name.push_str(ext);
    }

    format!("{:03}-{}", index.saturating_add(1), name)
}

fn extension_from_content_type(content_type: Option<&str>) -> Option<&'static str> {
    match media_type(content_type?).to_ascii_lowercase().as_str() {
        "image/jpeg" => Some("jpg"),
        "image/png" => Some("png"),
        "image/gif" => Some("gif"),
        "image/webp" => Some("webp"),
        "image/svg+xml" => Some("svg"),
        "image/avif" => Some("avif"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(index: usize, url: &str, content_type: Option<&str>) -> String {
        image_file_name(index, &Url::parse(url).unwrap(), content_type)
    }

    #[test]
    fn file_names_are_numbered_sanitized_and_extended() {
        let cases = [
            ("https://e.com/a/photo.JPG?size=2#x", None, "001-photo.JPG"),
            ("https://e.com/a/photo", Some("image/png"), "001-photo.png"),
            (
                "https://e.com/a/photo.gif",
                Some("image/png"),
                "001-photo.gif",
            ),
            (
                "https://e.com/a/photo",
                Some(" IMAGE/JPEG; q=1"),
                "001-photo.jpg",
            ),
            (
                "https://e.com/a/photo",
                Some("image/x-unknown"),
                "001-photo",
            ),
            ("https://e.com/", Some("image/webp"), "001-image.webp"),
            ("https://e.com/a/", None, "001-image"),
            ("https://e.com/my%20pic%3F.png", None, "001-my-20pic-3F.png"),
            (
                "https://e.com/%2E%2E",
                Some("image/svg+xml"),
                "001-image.svg",
            ),
        ];
        for (url, content_type, expected) in cases {
            assert_eq!(name(0, url, content_type), expected, "{url}");
        }
        assert_eq!(name(41, "https://e.com/x.png", None), "042-x.png");
    }
}
