//! Conservative content selection. No scoring engine or minimum word count.
//! Auto chooses one article (including its siblings inside that article), or one
//! main container; multiple articles never collapse to a single first card.
//! Explicit selectors must match exactly once. Full mode performs no UI cleanup.
use crate::{content::PreparedPage, dom, metadata::selector};
use anyhow::{Result, bail};
use ego_tree::NodeId;
use scraper::{ElementRef, Html};
use std::collections::{HashMap, HashSet};
use url::Url;

/// Selection policy; explicit selectors are separate, mutually exclusive CLI input.
#[derive(Clone, Copy, Debug, Default)]
pub enum ExtractMode {
    /// Prefer a unique article/main, otherwise warn and retain the body.
    #[default]
    Auto,
    /// Keep all prepared body content, including comments and navigation.
    Full,
}

impl PreparedPage {
    /// Select a root, adopt referenced external definitions, then remove only
    /// demonstrably redundant UI. Returns errors for invalid/ambiguous selectors.
    /// All href fragments remain absolute source URLs, so excluded targets never
    /// become broken offline fragments. Metadata is not re-extracted from the root.
    pub fn select_content(&mut self, mode: ExtractMode, explicit: Option<&str>) -> Result<()> {
        ensure_usable_body(&self.doc)?;
        let root = match choose_root(&self.doc, mode, explicit)? {
            Root::WholeBody => return Ok(()),
            Root::Uncertain => {
                self.warnings
                    .push("no confident article root; retaining cleaned full body".into());
                return Ok(());
            }
            Root::Element(root) => root,
        };
        let html = adopt_references(&self.doc, root, &self.page_url)?;
        self.doc = Html::parse_document(&html);
        let remove = crate::cleanup::redundant_ui(&self.doc, &self.metadata, &self.page_url)?;
        dom::detach_all(&mut self.doc, remove);
        if explicit.is_none()
            && let Some(image) = &self.metadata.image
        {
            crate::images::add_cover(&mut self.doc, image)?;
        }
        Ok(())
    }
}

/// Result of root selection.
enum Root<'a> {
    /// Full mode: keep the prepared body and skip all cleanup.
    WholeBody,
    /// Auto mode found no confident root: keep the body and warn.
    Uncertain,
    /// The selected content root.
    Element(ElementRef<'a>),
}

/// Structures that count as content when an element has no text.
/// Audio does not count: an element with only an audio player is treated as empty.
const CONTENT_MEDIA: &str = "img, pre, table, math, video";

fn body(doc: &Html) -> Result<ElementRef<'_>> {
    doc.select(&selector("body")?)
        .next()
        .ok_or_else(|| anyhow::anyhow!("missing body"))
}

/// True when the element has nonblank text or a [`CONTENT_MEDIA`] structure.
fn has_content(element: ElementRef<'_>) -> Result<bool> {
    Ok(element.text().any(|s| !s.trim().is_empty())
        || element.select(&selector(CONTENT_MEDIA)?).next().is_some())
}

/// An empty body is an error, not a successful empty clipping.
fn ensure_usable_body(doc: &Html) -> Result<()> {
    if !has_content(body(doc)?)? {
        bail!("page contains no usable body content after preparation");
    }
    Ok(())
}

/// The element when the selector matches exactly once, otherwise `None`.
fn only_match<'a>(doc: &'a Html, css: &str) -> Result<Option<ElementRef<'a>>> {
    let css = selector(css)?;
    let mut matches = doc.select(&css);
    Ok(match (matches.next(), matches.next()) {
        (Some(element), None) => Some(element),
        _ => None,
    })
}

/// An explicit selector must match exactly one element inside the body.
/// It never falls back to a different root.
fn explicit_root<'a>(doc: &'a Html, css: &str) -> Result<ElementRef<'a>> {
    let count = doc.select(&selector(css)?).count();
    let Some(root) = only_match(doc, css)? else {
        bail!("content selector {css:?} matched {count} elements; expected exactly one");
    };
    let body = body(doc)?.id();
    if root.id() != body && !root.ancestors().any(|n| n.id() == body) {
        bail!("content selector must select body content");
    }
    Ok(root)
}

/// One article, else one article-body container, else one main container.
/// Several articles never collapse to the first one. An empty candidate is rejected.
fn auto_root(doc: &Html) -> Result<Option<ElementRef<'_>>> {
    let articles: Vec<_> = doc
        .select(&selector("body article, body [role='article']")?)
        .collect();
    let candidate = match articles.as_slice() {
        [article] => Some(*article),
        [] => only_match(
            doc,
            "body .entry-content, body [itemprop='articleBody'], body .article-content",
        )?,
        _ => None,
    };
    let candidate = match candidate {
        Some(candidate) => candidate,
        None => match only_match(doc, "body main, body [role='main']")? {
            Some(main) => main,
            None => return Ok(None),
        },
    };
    Ok(has_content(candidate)?.then_some(candidate))
}

fn choose_root<'a>(doc: &'a Html, mode: ExtractMode, explicit: Option<&str>) -> Result<Root<'a>> {
    if let Some(css) = explicit {
        return explicit_root(doc, css).map(Root::Element);
    }
    if matches!(mode, ExtractMode::Full) {
        return Ok(Root::WholeBody);
    }
    Ok(auto_root(doc)?.map_or(Root::Uncertain, Root::Element))
}

/// The fragment of an absolute link that points into the fetched page itself.
/// `None` for other pages, links without a fragment, and unparsable values.
pub(crate) fn same_page_fragment(href: &str, page_url: &Url) -> Option<String> {
    let mut url = Url::parse(href).ok()?;
    let fragment = url.fragment()?.to_owned();
    url.set_fragment(None);
    (url == *page_url).then_some(fragment)
}

/// True when `id` is the element itself or one of its descendants.
fn contains(element: ElementRef<'_>, id: NodeId) -> bool {
    element.descendants().any(|n| n.id() == id)
}

/// The block to copy for a referenced definition: its enclosing list item or
/// aside, else the definition itself. `None` when that block is or contains the root.
fn adoption_container<'a>(
    definition: ElementRef<'a>,
    root: ElementRef<'_>,
) -> Option<ElementRef<'a>> {
    let enclosing = definition
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|e| matches!(e.value().name(), "li" | "aside"))
        .filter(|e| !contains(*e, root.id()));
    let container = enclosing.unwrap_or(definition);
    (!contains(container, root.id())).then_some(container)
}

/// Serialize the root, then append each block outside it that the root links to
/// by same-page fragment (footnotes, definitions). Each block is appended once.
/// Not every vaguely named footer is adopted: only referenced targets.
fn adopt_references(doc: &Html, root: ElementRef<'_>, page_url: &Url) -> Result<String> {
    // Index ids once rather than scanning the full DOM for every reference.
    let mut targets = HashMap::new();
    for element in doc.select(&selector("[id]")?) {
        if let Some(id) = element.value().id() {
            targets.entry(id).or_insert(element);
        }
    }
    let inside: HashSet<_> = root.descendants().map(|n| n.id()).collect();
    let mut adopted = HashSet::new();
    let mut html = root.html();
    let links = selector("a[href]")?;
    let containers = root
        .select(&links)
        .filter_map(|link| same_page_fragment(link.value().attr("href")?, page_url))
        .filter_map(|fragment| adoption_container(*targets.get(fragment.as_str())?, root));
    for container in containers {
        if !inside.contains(&container.id()) && adopted.insert(container.id()) {
            html.push_str(&container.html());
        }
    }
    Ok(html)
}
