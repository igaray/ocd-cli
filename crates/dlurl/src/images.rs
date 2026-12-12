//! Recover static lazy/responsive image candidates without executing page code.
//! Choose the largest declared srcset candidate, bounded later by download limits.
//! Media queries/viewport behavior are not emulated: picture sources are fallbacks
//! when the img itself has no source. Width and density lists are ranked separately
//! by their numeric descriptor; mixed lists should not be authored by valid HTML.
use crate::dom;
use crate::metadata::selector;
use anyhow::Result;
use ego_tree::NodeId;
use scraper::{ElementRef, Html, Node, Selector};

/// Copy parsed fallback markup into the existing DOM without string substitution.
/// An explicit stack avoids recursive traversal of attacker-controlled nesting.
fn import_children(doc: &mut Html, parent: NodeId, source: &Html, root: NodeId) {
    let mut stack = vec![(root, parent)];
    while let Some((from, to)) = stack.pop() {
        let Some(node) = source.tree.get(from) else {
            continue;
        };
        let copied: Vec<_> = node
            .children()
            .filter_map(|child| Some((child.id(), append(doc, to, child.value().clone())?)))
            .collect();
        stack.extend(copied.into_iter().rev());
    }
}

/// Append a node under `parent` and return its id. `None` when `parent` is gone.
fn append(doc: &mut Html, parent: NodeId, value: Node) -> Option<NodeId> {
    Some(doc.tree.get_mut(parent)?.append(value).id())
}

/// Validate candidates before replacing an existing fallback source.
fn supported_source(source: &str) -> bool {
    if source.trim().is_empty() {
        return false;
    }
    match url::Url::parse(source.trim()) {
        Ok(url) => {
            matches!(url.scheme(), "http" | "https")
                || source
                    .trim()
                    .to_ascii_lowercase()
                    .starts_with("data:image/")
        }
        Err(url::ParseError::RelativeUrlWithoutBase) => true,
        Err(_) => false,
    }
}

/// Recover noscript image markup and common lazy sources before sanitization.
/// Imported markup goes through the same unsafe-element/URI cleanup as all HTML.
/// A source is attached to an existing img or picture fallback, not every variant.
pub fn recover(doc: &mut Html) -> Result<()> {
    import_noscript_images(doc)?;
    neutralize_noscript(doc)?;
    apply_best_sources(doc)
}

/// Parse the text of each noscript that holds an img, and import it as elements.
/// A noscript without an img is removed: it holds trackers or "enable JavaScript"
/// notices, and its content would otherwise appear as literal HTML source.
fn import_noscript_images(doc: &mut Html) -> Result<()> {
    let image = selector("img")?;
    let (fallbacks, other): (Vec<_>, Vec<_>) = doc
        .select(&selector("noscript")?)
        .map(|noscript| {
            let markup = noscript.text().collect::<String>();
            (noscript.id(), Html::parse_fragment(&markup))
        })
        .partition(|(_, fragment)| fragment.select(&image).next().is_some());
    dom::detach_all(doc, other.into_iter().map(|(id, _)| id));
    for (id, fragment) in fallbacks {
        // The literal fallback source is the noscript's existing text. Record it
        // before the import, so that imported text next to the image is kept.
        let literal: Vec<_> = doc
            .tree
            .get(id)
            .into_iter()
            .flat_map(|node| node.children())
            .filter(|node| matches!(node.value(), Node::Text(_)))
            .map(|node| node.id())
            .collect();
        import_children(doc, id, &fragment, fragment.root_element().id());
        dom::detach_all(doc, literal);
    }
    Ok(())
}

/// Turn every noscript into an ordinary container. Serializing and re-parsing a
/// noscript element can otherwise turn its imported children back into text.
fn neutralize_noscript(doc: &mut Html) -> Result<()> {
    let wrappers: Vec<_> = doc.select(&selector("noscript")?).map(|e| e.id()).collect();
    for id in wrappers {
        if let Some(mut node) = doc.tree.get_mut(id) {
            dom::rename_element(&mut node, "div");
        }
    }
    Ok(())
}

/// Give each img its best static source as an ordinary `src` attribute.
fn apply_best_sources(doc: &mut Html) -> Result<()> {
    let picture_source = selector("source[srcset]")?;
    let sources: Vec<_> = doc
        .select(&selector("img")?)
        .filter_map(|img| Some((img.id(), best_source(img, &picture_source)?)))
        .collect();
    for (id, source) in sources {
        dom::set_attr_at(doc, id, "src", &source);
    }
    Ok(())
}

/// Priority: the largest `data-srcset` (else `srcset`) candidate, a lazy
/// attribute, the img's own usable `src`, then a parent picture's source.
/// When `data-srcset` is present, `srcset` is not read.
fn best_source(img: ElementRef<'_>, picture_source: &Selector) -> Option<String> {
    let attr = |name| img.value().attr(name);
    let usable = |name| attr(name).filter(|source| supported_source(source));
    let responsive = || {
        attr("data-srcset")
            .or_else(|| attr("srcset"))
            .and_then(best_srcset)
    };
    let lazy = || {
        ["data-src", "data-original", "data-lazy-src"]
            .into_iter()
            .find_map(usable)
            .map(str::to_owned)
    };
    responsive()
        .or_else(lazy)
        .or_else(|| usable("src").map(str::to_owned))
        .or_else(|| picture_fallback(img, picture_source))
}

/// The first usable srcset of a `source` in the img's parent `picture`.
fn picture_fallback(img: ElementRef<'_>, picture_source: &Selector) -> Option<String> {
    img.parent()
        .and_then(ElementRef::wrap)
        .filter(|parent| parent.value().name() == "picture")?
        .select(picture_source)
        .find_map(|source| source.value().attr("srcset").and_then(best_srcset))
}

/// Add one metadata cover when selected article content has no images.
/// URL values are assigned as attributes, never interpolated into HTML source.
/// Existing body images always win: this does not inject a duplicate social image.
pub fn add_cover(doc: &mut Html, url: &url::Url) -> Result<()> {
    if doc.select(&selector("body img")?).next().is_some() {
        return Ok(());
    }
    let mut fragment = Html::parse_fragment("<figure><img alt='Cover image'></figure>");
    let id = fragment.select(&selector("img")?).next().map(|e| e.id());
    if let Some(id) = id {
        dom::set_attr_at(&mut fragment, id, "src", url.as_str());
    }
    if let Some(body) = doc.select(&selector("body")?).next().map(|e| e.id()) {
        import_children(doc, body, &fragment, fragment.root_element().id());
    }
    Ok(())
}

/// Parse srcset URL/descriptor tokens, preserving commas inside data URLs.
/// Malformed, nonpositive, and nonfinite descriptors are ignored. Comma-separated
/// ordinary URLs need no spaces. This is a static choice, not browser rendering.
pub fn best_srcset(input: &str) -> Option<String> {
    let mut rest = input.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
    let mut best: Option<(f64, String)> = None;
    while !rest.is_empty() {
        let data = rest.starts_with("data:");
        let end = rest
            .find(|c: char| c.is_whitespace() || (!data && c == ','))
            .unwrap_or(rest.len());
        // `end` comes from `find`, so it is always a character boundary.
        let (token, tail) = rest.split_at_checked(end).unwrap_or((rest, ""));
        rest = tail;
        let ended = token.ends_with(',') || rest.starts_with(',');
        let url = token.trim_end_matches(',');
        let rank = if ended {
            Some(1.0)
        } else {
            rest = rest.trim_start();
            let end = rest.find(',').unwrap_or(rest.len());
            let (descriptor, tail) = rest.split_at_checked(end).unwrap_or((rest, ""));
            let descriptor = descriptor.trim();
            let rank = if descriptor.is_empty() {
                Some(1.0)
            } else {
                descriptor
                    .strip_suffix('w')
                    .or_else(|| descriptor.strip_suffix('x'))
                    .and_then(|s| s.parse::<f64>().ok())
            };
            rest = tail;
            rank
        };
        if let Some(rank) = rank.filter(|n| n.is_finite() && *n > 0.0)
            && supported_source(url)
            && best.as_ref().is_none_or(|(old, _)| rank > *old)
        {
            best = Some((rank, url.to_owned()));
        }
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
    }
    best.map(|(_, url)| url)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Recover, then return each img src in document order (`-` when absent).
    fn sources(html: &str) -> Vec<String> {
        let mut doc = Html::parse_document(html);
        recover(&mut doc).unwrap();
        doc.select(&selector("img").unwrap())
            .map(|img| img.value().attr("src").unwrap_or("-").to_owned())
            .collect()
    }

    #[test]
    fn source_priority_is_srcset_then_lazy_then_src_then_picture() {
        let cases = [
            (
                "<img src=s.png data-src=l.png srcset='a.png 1x, b.png 2x'>",
                "b.png",
            ),
            ("<img srcset='a.png 1x' data-srcset='d.png 3x'>", "d.png"),
            ("<img src=s.png data-src=l.png>", "l.png"),
            (
                "<img src=s.png data-original=o.png data-lazy-src=z.png>",
                "o.png",
            ),
            ("<img src=s.png data-lazy-src=z.png>", "z.png"),
            ("<img src=s.png>", "s.png"),
            (
                "<picture><source srcset='p.png 2x'><img src=s.png></picture>",
                "s.png",
            ),
            (
                "<picture><source srcset='p.png 2x, q.png 3x'><img></picture>",
                "q.png",
            ),
            (
                "<picture><source srcset='bad -1w'><source srcset='r.png'><img></picture>",
                "r.png",
            ),
            ("<div><source srcset='p.png'><img></div>", "-"),
            ("<img>", "-"),
        ];
        for (html, expected) in cases {
            assert_eq!(sources(html), [expected], "{html}");
        }
    }

    #[test]
    fn unsupported_candidates_never_replace_a_usable_source() {
        let cases = [
            ("<img src=s.png data-src='javascript:x'>", "s.png"),
            ("<img src=s.png data-src=' '>", "s.png"),
            ("<img src=s.png srcset='javascript:x 2x'>", "s.png"),
            // An unusable data-srcset hides srcset: only one of the two is read.
            (
                "<img src=s.png data-srcset='bad -1w' srcset='a.png 2x'>",
                "s.png",
            ),
            // An unsupported src stays as written. Sanitization removes it later.
            ("<img src='javascript:x'>", "javascript:x"),
            (
                "<img src='data:image/png;base64,AA' data-src='data:text/html,x'>",
                "data:image/png;base64,AA",
            ),
        ];
        for (html, expected) in cases {
            assert_eq!(sources(html), [expected], "{html}");
        }
    }

    #[test]
    fn supported_sources_are_web_relative_or_inline_images() {
        for ok in [
            "a.png",
            "/a.png",
            "//cdn.example/a.png",
            " https://e.com/a ",
            "DATA:image/png;base64,AA",
        ] {
            assert!(supported_source(ok), "{ok}");
        }
        for bad in [
            "",
            "  ",
            "javascript:x",
            "data:text/html,x",
            "file:///a",
            "http://",
        ] {
            assert!(!supported_source(bad), "{bad}");
        }
    }

    #[test]
    fn noscript_images_are_imported_as_elements_in_a_div() {
        let mut doc = Html::parse_document(
            "<body><noscript>text <figure><img src=a.png alt='A &amp; B'><figcaption>Cap</figcaption></figure> tail</noscript>\
             <noscript><p>no image here</p></noscript>\
             <noscript><iframe src='https://tracker.example/ns.html'></iframe></noscript></body>",
        );
        recover(&mut doc).unwrap();
        let body = doc.select(&selector("body").unwrap()).next().unwrap();
        // Text next to the image is kept. Only the literal fallback source goes.
        // Noscript blocks without an image are removed.
        assert_eq!(
            body.inner_html(),
            "<div>text <figure><img src=\"a.png\" alt=\"A &amp; B\"><figcaption>Cap</figcaption></figure> tail</div>"
        );
    }

    #[test]
    fn noscript_text_beside_an_image_reaches_the_markdown() {
        let url = url::Url::parse("https://example.com/a").unwrap();
        let html = "<article><p>Intro</p><noscript>See <img src=a.png alt=Chart> above</noscript></article>";
        let page = crate::content::PreparedPage::prepare(html, &url).unwrap();
        let markdown = crate::markdown::convert(&page.html().unwrap()).unwrap();
        assert!(
            markdown.contains("See ![Chart](https://example.com/a.png) above"),
            "{markdown}"
        );
        assert!(!markdown.contains("<img"), "{markdown}");
    }

    #[test]
    fn noscript_without_an_image_never_reaches_the_markdown() {
        let url = url::Url::parse("https://example.com/a").unwrap();
        let html = "<body><noscript><iframe src='https://tracker.example/ns.html'></iframe></noscript>\
                    <p>Text</p><noscript>Please enable JavaScript.</noscript></body>";
        let mut page = crate::content::PreparedPage::prepare(html, &url).unwrap();
        page.select_content(crate::extraction::ExtractMode::Full, None)
            .unwrap();
        let markdown = crate::markdown::convert(&page.html().unwrap()).unwrap();
        assert_eq!(markdown, "Text");
    }

    #[test]
    fn deep_fallback_markup_is_copied_without_recursion() {
        let depth = 5_000;
        let html = format!(
            "<noscript>{}<img src=deep.png>{}</noscript>",
            "<div>".repeat(depth),
            "</div>".repeat(depth)
        );
        assert_eq!(sources(&html), ["deep.png"]);
    }

    #[test]
    fn cover_is_added_once_and_only_without_body_images() {
        let url = url::Url::parse("https://example.com/c.png?a=1&b=\"2\"").unwrap();
        let mut doc = Html::parse_document("<body><p>Text</p></body>");
        add_cover(&mut doc, &url).unwrap();
        add_cover(&mut doc, &url).unwrap();
        let images: Vec<_> = doc.select(&selector("body img").unwrap()).collect();
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].value().attr("src"), Some(url.as_str()));
        assert_eq!(images[0].value().attr("alt"), Some("Cover image"));
        let mut with_image = Html::parse_document("<body><img src=x.png></body>");
        add_cover(&mut with_image, &url).unwrap();
        assert_eq!(with_image.select(&selector("img").unwrap()).count(), 1);
    }
}
