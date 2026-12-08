//! Removal of demonstrably redundant UI from a selected content root.
//!
//! Each rule returns node ids and changes nothing. A block is redundant only when
//! everything it shows is already held elsewhere: headings, the title, or
//! retained metadata. Blocks with code, figures, tables or other protected
//! content always stay. When a rule is uncertain, the block stays.

use crate::dom;
use crate::extraction::same_page_fragment;
use crate::metadata::{Metadata, selector};
use anyhow::Result;
use ego_tree::NodeId;
use scraper::{ElementRef, Html, Selector};
use std::collections::HashSet;
use url::Url;

/// Content that makes any block worth keeping.
const PROTECTED: &str = "pre, code, samp, figure, img, table, blockquote, math, dlurl-math, .katex, mjx-container, video, audio, details";
const TOC: &str = "#ez-toc-container, .toc, #toc, nav[aria-label='Table of contents']";

/// Ids of every redundant block in the selected document, in rule order.
pub fn redundant_ui(doc: &Html, metadata: &Metadata, page_url: &Url) -> Result<Vec<NodeId>> {
    let protected = selector(PROTECTED)?;
    let mut ids = redundant_tocs(doc, page_url, &protected)?;
    ids.extend(duplicate_title(doc, &metadata.title, &protected)?);
    ids.extend(redundant_times(doc, metadata, &protected)?);
    // The wrapper rule depends on the time labels marked above.
    let wrappers = redundant_posted_on(doc, &ids, &protected)?;
    ids.extend(wrappers);
    ids.extend(redundant_tags(doc, &metadata.tags, &protected)?);
    Ok(ids)
}

/// Lowercased, whitespace-collapsed visible text. For labels, never for prose or code.
fn label(element: ElementRef<'_>) -> String {
    normalized(&element.text().collect::<String>())
}

fn normalized(text: &str) -> String {
    dom::collapse_whitespace(text).to_lowercase()
}

/// Remove each part from the text, in order.
fn without<S: AsRef<str>>(text: String, parts: impl IntoIterator<Item = S>) -> String {
    parts
        .into_iter()
        .fold(text, |rest, part| rest.replace(part.as_ref(), ""))
}

/// True when only whitespace and the listed separator characters remain.
fn is_blank(text: &str, separators: &str) -> bool {
    text.chars()
        .all(|c| c.is_whitespace() || separators.contains(c))
}

fn has(element: ElementRef<'_>, css: &Selector) -> bool {
    element.select(css).next().is_some()
}

/// TOCs are removed only if every link is a same-page heading link and the
/// container has no unique prose or protected content.
fn redundant_tocs(doc: &Html, page_url: &Url, protected: &Selector) -> Result<Vec<NodeId>> {
    let headings: HashSet<String> = doc
        .select(&selector("h1,h2,h3,h4,h5,h6")?)
        .map(label)
        .collect();
    let links = selector("a[href]")?;
    Ok(doc
        .select(&selector(TOC)?)
        .filter(|toc| !has(*toc, protected))
        .filter(|toc| is_heading_index(*toc, &links, &headings, page_url))
        .map(|toc| toc.id())
        .collect())
}

fn is_heading_index(
    toc: ElementRef<'_>,
    links: &Selector,
    headings: &HashSet<String>,
    page_url: &Url,
) -> bool {
    let links: Vec<_> = toc.select(links).collect();
    let all_headings = !links.is_empty()
        && links.iter().all(|link| {
            headings.contains(&label(*link))
                && link
                    .value()
                    .attr("href")
                    .is_some_and(|href| same_page_fragment(href, page_url).is_some())
        });
    if !all_headings {
        return false;
    }
    let residual = without(label(toc), links.iter().map(|link| label(*link)));
    let residual = without(residual, ["table of contents", "toggle", "contents"]);
    residual.trim().is_empty()
}

/// Suppress only the leading H1 that equals the document title, never arbitrary H1s.
fn duplicate_title(doc: &Html, title: &str, protected: &Selector) -> Result<Option<NodeId>> {
    Ok(doc
        .select(&selector("h1")?)
        .next()
        .filter(|h1| !has(*h1, protected))
        .filter(|h1| {
            dom::collapse_whitespace(&h1.text().collect::<String>())
                == dom::collapse_whitespace(title)
        })
        .map(|h1| h1.id()))
}

/// Drop numeric machine-dated labels only on an exact metadata timestamp match.
/// Never guess localized dates or discard annotated or linked time content.
fn redundant_times(doc: &Html, metadata: &Metadata, protected: &Selector) -> Result<Vec<NodeId>> {
    let anchor = selector("a")?;
    Ok(doc
        .select(&selector("time[datetime]")?)
        .filter(|time| !has(*time, protected) && !has(*time, &anchor))
        .filter(|time| {
            let stamp = time.value().attr("datetime");
            stamp.is_some()
                && (stamp == metadata.published.as_deref() || stamp == metadata.modified.as_deref())
        })
        .filter(|time| is_numeric_date(&time.text().collect::<String>()))
        .map(|time| time.id())
        .collect())
}

fn is_numeric_date(text: &str) -> bool {
    text.chars()
        .all(|c| c.is_ascii_digit() || c.is_whitespace() || "/.-:TZ+".contains(c))
}

/// A Published/Updated wrapper is redundant only when every time inside it is
/// already marked and nothing but those labels remains.
fn redundant_posted_on(doc: &Html, marked: &[NodeId], protected: &Selector) -> Result<Vec<NodeId>> {
    let anchor = selector("a")?;
    let time = selector("time")?;
    Ok(doc
        .select(&selector(".site-posted-on")?)
        .filter(|block| !has(*block, &anchor) && !has(*block, protected))
        .filter(|block| is_date_wrapper(*block, &time, marked))
        .map(|block| block.id())
        .collect())
}

fn is_date_wrapper(block: ElementRef<'_>, time: &Selector, marked: &[NodeId]) -> bool {
    let times: Vec<_> = block.select(time).collect();
    if times.is_empty() || !times.iter().all(|time| marked.contains(&time.id())) {
        return false;
    }
    let rest = without(label(block), times.iter().map(|time| label(*time)));
    let rest = without(rest, ["published", "updated", "modified"]);
    is_blank(&rest, ":;")
}

/// Remove article tag blocks only if all visible tag values were retained.
fn redundant_tags(doc: &Html, tags: &[String], protected: &Selector) -> Result<Vec<NodeId>> {
    Ok(doc
        .select(&selector(".tags-links, .post-tags")?)
        .filter(|block| !has(*block, protected))
        .filter(|block| {
            let rest = without(label(*block), ["tagged"]);
            let rest = without(rest, tags.iter().map(|tag| normalized(tag)));
            is_blank(&rest, ",:;")
        })
        .map(|block| block.id())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_are_removed_in_order() {
        assert_eq!(without("a b a c".into(), ["a", "c"]), " b  ");
        // Order matters: the longer label must be removed before its substring.
        assert_eq!(
            without(
                "table of contents".into(),
                ["table of contents", "contents"]
            ),
            ""
        );
        assert_eq!(
            without(
                "table of contents".into(),
                ["contents", "table of contents"]
            ),
            "table of "
        );
        assert_eq!(without("same".into(), Vec::<String>::new()), "same");
    }

    #[test]
    fn blank_and_numeric_date_checks() {
        assert!(is_blank(" : ;\n", ":;"));
        assert!(is_blank("", ""));
        assert!(!is_blank("by", ":;"));
        assert!(is_numeric_date("2022-09-06T10:00:00+02:00"));
        assert!(is_numeric_date("06/09/2022"));
        assert!(!is_numeric_date("September 6"));
    }
}
