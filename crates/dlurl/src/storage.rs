//! Local storage: atomic file writes and archive folder reservation.
//!
//! A storage failure is always an error for the caller. Nothing here retries,
//! and nothing here overwrites or reuses an existing archive entry.

use anyhow::{Context, Result, anyhow};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;
use url::Url;
use uuid::Uuid;

pub async fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let temporary = path.with_file_name(format!(".dlurl-{}.tmp", Uuid::now_v7()));
    let result = async {
        let mut file = tokio::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .await
            .with_context(|| format!("failed to create temporary file for {}", path.display()))?;
        file.write_all(bytes)
            .await
            .with_context(|| format!("failed to write {}", path.display()))?;
        file.sync_all()
            .await
            .with_context(|| format!("failed to sync {}", path.display()))?;
        drop(file);
        tokio::fs::rename(&temporary, path)
            .await
            .with_context(|| format!("failed to publish {}", path.display()))?;
        Ok(())
    }
    .await;
    if result.is_err() {
        remove_temporary_file(&temporary).await;
    }
    result
}

pub async fn remove_temporary_file(path: &Path) {
    if let Err(error) = tokio::fs::remove_file(path).await
        && error.kind() != std::io::ErrorKind::NotFound
    {
        eprintln!(
            "warning: failed to remove temporary file {}: {error}",
            path.display()
        );
    }
}

/// Reserve a new archive directory without reusing any existing filesystem entry.
///
/// # Naming policy
///
/// The base name is `<title-slug>-<url-hash>`. The title is lowercased and only
/// ASCII letters and digits are retained; runs of all other characters become
/// one hyphen. Empty or non-ASCII-only titles fall back to the final URL's
/// hostname (and ultimately `page` if no usable hostname exists). The slug is
/// limited to 70 ASCII bytes, cutting at the last word boundary within that
/// limit when possible; a single longer word is cut at 70 bytes. Trailing
/// hyphens are removed. The hash and numeric suffix are outside that limit.
///
/// The hash is the first 12 lowercase hexadecimal characters (48 bits) of
/// SHA-256 over `final_url.as_str().as_bytes()`: the URL crate's serialized
/// final response URL after redirects, not the requested URL, HTML canonical
/// URL, title, or downloaded content. Query parameters (including their order)
/// and any fragment present in that URL are retained; no tracking parameters
/// are stripped or additional canonicalization performed. This is a stable
/// naming aid, not an integrity check, unique identifier, or privacy guarantee.
///
/// # Existing downloads and concurrent runs
///
/// Try the base name first, then `-2`, `-3`, and so on, selecting the first
/// available name. Each attempt uses atomic `create_dir`, not an existence
/// check followed by `create_dir_all`. An existing directory, regular file,
/// or symlink is a collision and is never opened, deleted, or overwritten.
/// Concurrent downloads therefore reserve distinct folders. Even an unlikely
/// truncated-hash collision is handled exactly like a repeat download.
///
/// The title remains part of the name: a changed title can produce a different
/// base name for the same URL. Existing UUID folders are left untouched; no
/// migration, deduplication, or in-place update is attempted. A failed download
/// may leave a partial folder, which future runs also treat as occupied.
///
/// # Errors
///
/// Missing parent directories are created. Permission errors, invalid parent
/// paths, and other non-collision I/O failures are returned with path context;
/// they do not trigger endless suffix retries. Exhausting the numeric suffix
/// range is also an error.
pub async fn create_archive_folder(parent: &Path, title: &str, final_url: &Url) -> Result<PathBuf> {
    tokio::fs::create_dir_all(parent)
        .await
        .with_context(|| format!("failed to create output directory {}", parent.display()))?;
    let base = archive_folder_name(title, final_url);
    for number in 1..=u64::MAX {
        let name = if number == 1 {
            base.clone()
        } else {
            format!("{base}-{number}")
        };
        let folder = parent.join(name);
        match tokio::fs::create_dir(&folder).await {
            Ok(()) => return Ok(folder),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("failed to create archive {}", folder.display()));
            }
        }
    }
    Err(anyhow!("archive folder suffixes exhausted for {base}"))
}

/// Longest title slug in an archive folder name, in ASCII bytes.
const SLUG_LIMIT: usize = 70;

/// Build the deterministic base name used by [`create_archive_folder`].
///
/// This pure function does not reserve a directory or test for collisions.
/// SHA-256's first six bytes encode to exactly twelve lowercase hex digits.
fn archive_folder_name(title: &str, final_url: &Url) -> String {
    let usable_title = title.chars().any(|ch| ch.is_ascii_alphanumeric());
    let mut slug = slugify(if usable_title {
        title
    } else {
        final_url.host_str().unwrap_or("page")
    });
    if slug.len() > SLUG_LIMIT {
        let end = slug
            .get(..SLUG_LIMIT)
            .and_then(|head| head.rfind('-'))
            .filter(|&index| index > 0)
            .unwrap_or(SLUG_LIMIT);
        slug.truncate(end);
    }
    let digest = Sha256::digest(final_url.as_str().as_bytes());
    let hash = digest.iter().take(6).fold(String::new(), |mut hash, byte| {
        // Writing to a String cannot fail.
        let _ = write!(hash, "{byte:02x}");
        hash
    });
    format!("{slug}-{hash}")
}

/// Lowercase ASCII filename slug; punctuation becomes hyphens, empty becomes `page`.
///
/// The Markdown filename retains its existing unbounded title slug. Only the
/// archive folder applies a 70-character limit and hostname fallback.
pub fn slugify(input: &str) -> String {
    let mut slug = String::new();
    let mut last_was_dash = false;

    for ch in input.chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
            last_was_dash = false;
        } else if !last_was_dash && !slug.is_empty() {
            slug.push('-');
            last_was_dash = true;
        }
    }

    while slug.ends_with('-') {
        slug.pop();
    }

    if slug.is_empty() {
        "page".to_string()
    } else {
        slug
    }
}

pub fn sanitize_file_component(input: &str) -> String {
    input
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_') {
                ch
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "0f115db062b7";

    fn name(title: &str) -> String {
        archive_folder_name(title, &Url::parse("https://example.com/").unwrap())
    }

    #[test]
    fn archive_names_are_readable_slugs() {
        assert_eq!(name("Hello, WORLD!"), format!("hello-world-{HASH}"));
        assert_eq!(name("CON"), format!("con-{HASH}"));
        assert_eq!(name("../../Hello / world"), format!("hello-world-{HASH}"));
    }

    #[test]
    fn unusable_titles_fall_back_to_the_hostname() {
        for title in ["", "   ", "../", "日本語"] {
            assert_eq!(name(title), format!("example-com-{HASH}"), "{title:?}");
        }
    }

    #[test]
    fn archive_slugs_are_cut_at_a_word_boundary_within_the_limit() {
        let long_word = "a".repeat(100);
        assert_eq!(name(&long_word), format!("{}-{HASH}", "a".repeat(70)));
        let words = format!("{} long-word", "a".repeat(65));
        assert_eq!(name(&words), format!("{}-{HASH}", "a".repeat(65)));
    }

    #[test]
    fn archive_hash_covers_query_and_fragment() {
        let named = |url: &str| archive_folder_name("Article", &Url::parse(url).unwrap());
        let query = named("https://example.com/article?x=1");
        assert_eq!(query, "article-bbeb72461110");
        assert_ne!(query, named("https://example.com/article?x=2"));
        assert_ne!(query, named("https://example.com/article?x=1#part"));
    }

    #[tokio::test]
    async fn archive_reservation_preserves_entries_and_handles_concurrency() {
        let parent = std::env::temp_dir().join(format!("dlurl-names-{}", Uuid::now_v7()));
        let url = Url::parse("https://example.com/").unwrap();
        let first = create_archive_folder(&parent, "Hello", &url).await.unwrap();
        let base = parent.join("hello-0f115db062b7");
        assert_eq!(first, base);
        tokio::fs::write(first.join("keep.md"), b"untouched")
            .await
            .unwrap();
        let blocked = parent.join("hello-0f115db062b7-2");
        tokio::fs::write(&blocked, b"occupied").await.unwrap();
        let (a, b) = tokio::join!(
            create_archive_folder(&parent, "Hello", &url),
            create_archive_folder(&parent, "Hello", &url)
        );
        let mut actual = vec![a.unwrap(), b.unwrap()];
        actual.sort();
        assert_eq!(
            actual,
            [
                parent.join("hello-0f115db062b7-3"),
                parent.join("hello-0f115db062b7-4")
            ]
        );
        assert_eq!(
            tokio::fs::read(first.join("keep.md")).await.unwrap(),
            b"untouched"
        );
        assert_eq!(tokio::fs::read(&blocked).await.unwrap(), b"occupied");
        assert!(
            create_archive_folder(&blocked, "Hello", &url)
                .await
                .is_err()
        );
        #[cfg(unix)]
        {
            let link = parent.join("hello-0f115db062b7-5");
            std::os::unix::fs::symlink(parent.join("missing"), &link).unwrap();
            let next = create_archive_folder(&parent, "Hello", &url).await.unwrap();
            assert_eq!(next, parent.join("hello-0f115db062b7-6"));
            assert!(
                tokio::fs::symlink_metadata(&link)
                    .await
                    .unwrap()
                    .file_type()
                    .is_symlink()
            );
        }
        tokio::fs::remove_dir_all(parent).await.unwrap();
    }

    #[tokio::test]
    async fn atomic_writes_replace_complete_files_and_clean_up_errors() {
        let folder = std::env::temp_dir().join(Uuid::now_v7().to_string());
        tokio::fs::create_dir(&folder).await.unwrap();
        let path = folder.join("article.md");
        atomic_write(&path, b"old").await.unwrap();
        atomic_write(&path, b"new").await.unwrap();
        assert_eq!(tokio::fs::read(&path).await.unwrap(), b"new");

        let blocked = folder.join("blocked.md");
        tokio::fs::create_dir(&blocked).await.unwrap();
        let error = atomic_write(&blocked, b"content").await.unwrap_err();
        assert!(format!("{error:#}").contains("blocked.md"));
        let mut entries = tokio::fs::read_dir(&folder).await.unwrap();
        while let Some(entry) = entries.next_entry().await.unwrap() {
            assert!(!entry.file_name().to_string_lossy().starts_with(".dlurl-"));
        }
        assert!(
            atomic_write(&folder.join("missing/image.png"), b"image")
                .await
                .is_err()
        );
        tokio::fs::remove_dir_all(&folder).await.unwrap();
    }
}
