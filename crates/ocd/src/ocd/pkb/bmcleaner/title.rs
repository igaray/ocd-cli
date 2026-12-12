//! Finds the title of a link: a fixed short title for known hosts, otherwise
//! the `<title>` of the fetched page.

use crate::ocd::pkb::bmcleaner::line::Line;
use reqwest::Client;
use reqwest::Url;
use scraper::Html;
use scraper::Selector;
use std::time::Duration;

pub(super) const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

pub(super) async fn complete_title(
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

pub(super) fn shortcut_title(link: &str) -> Option<&'static str> {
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
