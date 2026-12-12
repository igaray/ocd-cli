//! Bounded HTTP fetching for the page and its images.
//!
//! Every request has a body-size limit, a Content-Type check and at most three
//! attempts. Only transient failures are retried. Nothing here writes files.

use anyhow::{Context, Result, anyhow};
use reqwest::header::{CONTENT_TYPE, RETRY_AFTER};
use std::time::Duration;
use url::Url;

#[derive(Clone, Copy)]
pub enum ResourceKind {
    Page,
    Image,
}

impl ResourceKind {
    const fn name(self) -> &'static str {
        match self {
            Self::Page => "webpage",
            Self::Image => "image",
        }
    }
}

pub struct Fetched {
    pub final_url: Url,
    pub content_type: Option<String>,
    pub bytes: Vec<u8>,
}

/// Attempts per request, counting the first one.
const MAX_ATTEMPTS: u32 = 3;
/// Delay before the second attempt. It doubles for each later attempt.
const BACKOFF_BASE: Duration = Duration::from_millis(250);
/// A server may ask for a longer wait. The request then fails without a retry.
const MAX_RETRY_DELAY: Duration = Duration::from_secs(30);

/// One failed attempt, with the wait the server asked for, if any.
struct Failure {
    error: anyhow::Error,
    retry_after: Option<Duration>,
}

/// Fetch with bounded retries. Each retry is reported on stderr.
/// The returned error names the resource, the URL and the last attempt.
pub async fn fetch(
    client: &reqwest::Client,
    url: &Url,
    kind: ResourceKind,
    max_bytes: u64,
) -> Result<Fetched> {
    let mut attempt: u32 = 0;
    loop {
        let failure = match fetch_once(client, url, kind, max_bytes).await {
            Ok(fetched) => return Ok(fetched),
            Err(failure) => failure,
        };
        let number = attempt.saturating_add(1);
        // retry_delay returns None on the last attempt, so the loop always ends.
        let Some(delay) = retry_delay(&failure.error, attempt, failure.retry_after) else {
            return Err(failure.error).with_context(|| {
                format!(
                    "failed to download {} {url} (attempt {number}/{MAX_ATTEMPTS})",
                    kind.name()
                )
            });
        };
        eprintln!(
            "warning: {} {url} failed (attempt {number}/{MAX_ATTEMPTS}): {:#}; retrying in {} ms",
            kind.name(),
            failure.error,
            delay.as_millis()
        );
        tokio::time::sleep(delay).await;
        attempt = number;
    }
}

/// A buffer length as a byte count. A length that does not fit is the maximum,
/// so it is over every limit.
fn byte_count(length: usize) -> u64 {
    u64::try_from(length).unwrap_or(u64::MAX)
}

/// The wait before the next attempt, or `None` when the failure is final.
/// `attempt` counts from zero.
fn retry_delay(
    error: &anyhow::Error,
    attempt: u32,
    retry_after: Option<Duration>,
) -> Option<Duration> {
    if attempt.saturating_add(1) >= MAX_ATTEMPTS {
        return None;
    }
    // Response::chunk wraps transport failures in a Decode error. Inspect the
    // chain rather than treating every Decode error as a permanent failure.
    if error.chain().any(|cause| {
        cause.downcast_ref::<std::io::Error>().is_some_and(|error| {
            matches!(
                error.kind(),
                std::io::ErrorKind::InvalidData | std::io::ErrorKind::InvalidInput
            )
        })
    }) {
        return None;
    }
    let retryable = error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<reqwest::Error>())
        .any(|error| {
            error.is_timeout()
                || error.is_connect()
                || error.is_body()
                || error
                    .status()
                    .is_some_and(|status| matches!(status.as_u16(), 429 | 500 | 502 | 503 | 504))
        });
    if !retryable {
        return None;
    }
    let delay = retry_after.unwrap_or_else(|| BACKOFF_BASE.saturating_mul(1 << attempt));
    // Do not retry early when a server requests a wait beyond our bounded budget.
    (delay <= MAX_RETRY_DELAY).then_some(delay)
}

/// One attempt. `Retry-After` is read before the status check, so that an
/// error status still carries the wait the server asked for.
async fn fetch_once(
    client: &reqwest::Client,
    url: &Url,
    kind: ResourceKind,
    max_bytes: u64,
) -> Result<Fetched, Failure> {
    let response = client
        .get(url.clone())
        .send()
        .await
        .map_err(|error| without_request_url(error, url))
        .context("failed to send the request")
        .map_err(|error| Failure {
            error,
            retry_after: None,
        })?;
    let retry_after = response
        .headers()
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(parse_retry_after);
    read_response(response, url, kind, max_bytes)
        .await
        .map_err(|error| Failure { error, retry_after })
}

/// Drop the URL from a transport error when it is the requested URL, which the
/// caller's message already names. A different URL (after a redirect) is kept.
fn without_request_url(error: reqwest::Error, url: &Url) -> reqwest::Error {
    if error.url() == Some(url) {
        error.without_url()
    } else {
        error
    }
}

/// Check the status, then read the checked body.
async fn read_response(
    response: reqwest::Response,
    url: &Url,
    kind: ResourceKind,
    max_bytes: u64,
) -> Result<Fetched> {
    let response = response
        .error_for_status()
        .map_err(|error| without_request_url(error, url))
        .context("server returned an error HTTP status")?;
    let final_url = response.url().clone();
    let body = read_checked(response, kind, max_bytes).await;
    // The caller's message names the requested URL. Name the final URL only
    // when a redirect made it different.
    let (content_type, bytes) = if final_url == *url {
        body?
    } else {
        body.with_context(|| format!("redirected to {final_url}"))?
    };
    Ok(Fetched {
        final_url,
        content_type,
        bytes,
    })
}

/// Check Content-Type and size, then read the body within the limit.
/// Returns the Content-Type value and the body.
async fn read_checked(
    mut response: reqwest::Response,
    kind: ResourceKind,
    max_bytes: u64,
) -> Result<(Option<String>, Vec<u8>)> {
    let too_large = || anyhow!("response exceeds the {max_bytes}-byte body limit");
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .map(|value| value.to_str())
        .transpose()
        .context("server returned an invalid Content-Type header")?
        .map(str::to_owned);
    match kind {
        ResourceKind::Page => validate_html_content_type(content_type.as_deref())?,
        ResourceKind::Image => validate_image_content_type(content_type.as_deref())?,
    }
    if response
        .content_length()
        .is_some_and(|length| length > max_bytes)
    {
        return Err(too_large());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .context("failed to read the response body")?
    {
        if byte_count(chunk.len()) > max_bytes.saturating_sub(byte_count(bytes.len())) {
            return Err(too_large());
        }
        bytes
            .try_reserve(chunk.len())
            .context("failed to allocate response body buffer")?;
        bytes.extend_from_slice(&chunk);
    }
    Ok((content_type, bytes))
}

fn parse_retry_after(value: &str) -> Option<Duration> {
    let value = value.trim();
    if let Ok(seconds) = value.parse::<u64>() {
        return Some(Duration::from_secs(seconds));
    }
    httpdate::parse_http_date(value).ok().map(|date| {
        date.duration_since(std::time::SystemTime::now())
            .unwrap_or_default()
    })
}

/// Media type of a Content-Type value: the text before the first `;`, trimmed.
/// Letter case is kept. Compare without regard to case.
pub fn media_type(content_type: &str) -> &str {
    content_type.split(';').next().unwrap_or("").trim()
}

/// The `charset` parameter of a Content-Type value, without surrounding quotes.
fn charset(content_type: &str) -> Option<&str> {
    content_type.split(';').skip(1).find_map(|parameter| {
        let (name, value) = parameter.trim().split_once('=')?;
        name.trim()
            .eq_ignore_ascii_case("charset")
            .then(|| value.trim().trim_matches('"'))
    })
}

/// Decode with the declared charset. An absent or unknown charset means UTF-8.
pub fn decode_html(bytes: &[u8], content_type: Option<&str>) -> String {
    let encoding = content_type
        .and_then(charset)
        .and_then(|label| encoding_rs::Encoding::for_label(label.as_bytes()))
        .unwrap_or(encoding_rs::UTF_8);
    encoding.decode(bytes).0.into_owned()
}

fn validate_image_content_type(content_type: Option<&str>) -> Result<()> {
    if let Some(content_type) = content_type {
        let is_image =
            media_type(content_type)
                .split_once('/')
                .is_some_and(|(category, subtype)| {
                    category.eq_ignore_ascii_case("image") && !subtype.is_empty()
                });
        if !is_image {
            return Err(anyhow!(
                "image returned non-image content: Content-Type {content_type:?}"
            ));
        }
    }
    Ok(())
}

fn validate_html_content_type(content_type: Option<&str>) -> Result<()> {
    // Servers sometimes omit Content-Type; reject only explicitly non-HTML responses.
    if let Some(content_type) = content_type {
        let media_type = media_type(content_type);
        if !media_type.eq_ignore_ascii_case("text/html")
            && !media_type.eq_ignore_ascii_case("application/xhtml+xml")
        {
            return Err(anyhow!(
                "webpage returned non-HTML content: Content-Type {content_type:?}"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_content_types() {
        for content_type in [
            None,
            Some("image/png"),
            Some(" IMAGE/SVG+XML ; charset=utf-8"),
        ] {
            assert!(validate_image_content_type(content_type).is_ok());
        }
        for content_type in ["text/html", "application/json", "image/", ""] {
            assert!(validate_image_content_type(Some(content_type)).is_err());
        }
    }

    #[test]
    fn retry_after_and_permanent_errors() {
        assert_eq!(parse_retry_after("2"), Some(Duration::from_secs(2)));
        assert_eq!(parse_retry_after("not a date"), None);
        assert_eq!(
            parse_retry_after("Sun, 06 Nov 1994 08:49:37 GMT"),
            Some(Duration::ZERO)
        );
        let future = std::time::SystemTime::now() + Duration::from_secs(60);
        assert!(
            parse_retry_after(&httpdate::fmt_http_date(future)).unwrap() > Duration::from_secs(30)
        );
        assert_eq!(retry_delay(&anyhow!("disk full"), 0, None), None);
        assert_eq!(retry_delay(&anyhow!("body limit exceeded"), 0, None), None);
    }

    #[test]
    fn html_charset_is_preserved() {
        assert_eq!(
            decode_html(b"caf\xe9", Some("text/html; charset=\"windows-1252\"")),
            "café"
        );
        assert_eq!(decode_html(b"\xef\xbb\xbfhello", None), "hello");
    }

    #[test]
    fn html_content_types() {
        for content_type in [
            None,
            Some("text/html"),
            Some(" TEXT/HTML ; charset=utf-8"),
            Some("application/xhtml+xml; charset=UTF-8"),
        ] {
            assert!(validate_html_content_type(content_type).is_ok());
        }
        for content_type in ["application/json", "image/png", "text/plain", ""] {
            assert!(validate_html_content_type(Some(content_type)).is_err());
        }
    }

    #[test]
    fn content_type_parts() {
        let cases = [
            ("text/html", "text/html", None),
            (
                " TEXT/HTML ; Charset = \"UTF-8\" ",
                "TEXT/HTML",
                Some("UTF-8"),
            ),
            (
                "image/svg+xml;charset=utf-8;q=1",
                "image/svg+xml",
                Some("utf-8"),
            ),
            (
                "text/html; boundary=x; charset=latin1",
                "text/html",
                Some("latin1"),
            ),
            ("text/html; charset", "text/html", None),
            ("; charset=x", "", Some("x")),
            ("", "", None),
        ];
        for (header, media, label) in cases {
            assert_eq!(media_type(header), media, "{header}");
            assert_eq!(charset(header), label, "{header}");
        }
    }
}
