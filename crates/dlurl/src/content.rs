//! Synchronous DOM preparation between fetching and resource downloads.
//!
//! Preparation itself retains the full body; `select_content` subsequently
//! chooses a conservative root and removes confirmed redundant UI. Metadata is captured
//! before head/scripts are removed. URL normalization precedes image discovery,
//! so failed downloads retain usable remote URLs and equivalent src values share
//! one download. No CSS, JavaScript, browser rendering, or network access occurs.
//!
//! This is not a general HTML sanitizer for embedding arbitrary input in a browser.
//! The result is input to Markdown conversion, not a trusted interactive document.

use crate::dom;
use crate::metadata::{self, Metadata, selector, web_url};
use anyhow::{Result, anyhow};
use ego_tree::{NodeId, NodeRef};
use scraper::{ElementRef, Html, Node, node::Element};
use std::collections::HashMap;
use url::Url;

/// One image to download.
#[derive(Debug)]
pub struct ImageSource {
    /// The `src` value as it stands in the prepared DOM. [`PreparedPage::rewrite_images`]
    /// finds the image again by this exact value.
    pub src: String,
    /// The URL to fetch: `src` without its fragment.
    pub url: Url,
}

/// Owned prepared document and metadata; keep alive until image rewriting ends.
pub struct PreparedPage {
    /// Metadata read from the original, unmodified DOM.
    pub metadata: Metadata,
    /// Effective HTTP(S) base: first valid base href, otherwise final fetch URL.
    pub base_url: Url,
    /// Nonfatal metadata/URL issues for the caller to report on stderr.
    pub warnings: Vec<String>,
    pub(crate) doc: Html,
    /// Final fetch URL, used to distinguish same-document references.
    pub(crate) page_url: Url,
}

impl PreparedPage {
    /// Parse once, extract metadata, then remove non-content/unsafe markup.
    ///
    /// Ordinary body text, figures, headers, footers, forms, hidden content and
    /// code examples remain. Recognized math scripts become inert LaTeX text
    /// surrounded by `$`/`$$`; other scripts and styles are removed. Iframes and
    /// embedded objects become descriptive source links rather than executable
    /// raw HTML. Static lazy/srcset/noscript sources are recovered before cleanup.
    ///
    /// Invalid optional metadata or URLs produce warnings. Empty text is allowed
    /// because an image-only document is legitimate. Internal selector errors
    /// propagate as errors. Call before creating the output directory.
    pub fn prepare(html: &str, final_url: &Url) -> Result<Self> {
        let mut doc = Html::parse_document(html);
        let base_url = doc
            .select(&selector("base[href]")?)
            .find_map(|e| web_url(final_url, e.value().attr("href")?))
            .unwrap_or_else(|| final_url.clone());
        let mut warnings = Vec::new();
        let metadata = metadata::extract(&doc, &base_url, final_url, &mut warnings)?;
        crate::images::recover(&mut doc)?;
        sanitize(&mut doc, &base_url, &mut warnings);
        Ok(Self {
            metadata,
            base_url,
            warnings,
            doc,
            page_url: final_url.clone(),
        })
    }

    /// Return sorted distinct absolute HTTP(S) `img[src]` requests.
    ///
    /// Inline data images remain in the DOM but are not downloaded. Recovered
    /// responsive/lazy candidates already occupy ordinary src attributes here.
    pub fn images(&self) -> Result<Vec<ImageSource>> {
        let mut images: Vec<_> = self
            .doc
            .select(&selector("body img[src]")?)
            .filter_map(|e| {
                let src = e.value().attr("src")?;
                let mut url = web_url(&self.base_url, src)?;
                url.set_fragment(None);
                Some(ImageSource {
                    src: src.to_owned(),
                    url,
                })
            })
            .collect();
        images.sort_by(|a, b| a.src.cmp(&b.src));
        images.dedup_by(|a, b| a.src == b.src);
        Ok(images)
    }

    /// Rewrite successful downloads by attribute value, never by string matching.
    /// `replacements` maps an [`ImageSource::src`] to a local file name.
    /// Failed downloads retain absolute URLs. Escaping/quote styles are handled
    /// by the HTML parser and serializer, including ampersands in query strings.
    pub fn rewrite_images(&mut self, replacements: &HashMap<String, String>) -> Result<()> {
        let updates: Vec<_> = self
            .doc
            .select(&selector("body img[src]")?)
            .filter_map(|e| Some((e.id(), replacements.get(e.value().attr("src")?)?)))
            .collect();
        for (id, local) in updates {
            dom::set_attr_at(&mut self.doc, id, "src", local);
        }
        Ok(())
    }

    /// Serialize only body contents, excluding title/head/JSON-LD leakage.
    /// HTML parse repairs may change markup formatting but do not summarize text.
    pub fn html(&self) -> Result<String> {
        self.doc
            .select(&selector("body")?)
            .next()
            .map(|e| e.inner_html())
            .ok_or_else(|| anyhow!("prepared DOM has no body"))
    }
}

/// What preparation does with one node. Deciding is separate from mutating,
/// so the decision reads the tree and the mutation never needs to.
#[derive(Debug, PartialEq)]
enum Action {
    /// Text, doctype and other non-element nodes.
    Keep,
    /// Comments, executable or non-content elements, and embeds without a usable source.
    Detach,
    /// A recognized math script becomes inert, delimited LaTeX text.
    Math(String),
    /// An embedded document becomes a descriptive link to its source.
    Link { href: Url, label: String },
    /// Any other element keeps its place and has its attributes cleaned.
    CleanAttributes,
}

/// Visit every node once. Ids are collected first because the tree changes.
fn sanitize(doc: &mut Html, base_url: &Url, warnings: &mut Vec<String>) {
    let ids: Vec<_> = doc.tree.nodes().map(|node| node.id()).collect();
    for id in ids {
        let Some(action) = doc.tree.get(id).map(|node| classify(node, base_url)) else {
            continue;
        };
        apply(doc, id, action, base_url, warnings);
    }
}

fn classify(node: NodeRef<'_, Node>, base_url: &Url) -> Action {
    let element = match node.value() {
        Node::Comment(_) => return Action::Detach,
        Node::Element(element) => element,
        _ => return Action::Keep,
    };
    match element.name() {
        "script" => math_script(node, element).map_or(Action::Detach, Action::Math),
        "head" | "style" | "base" | "link" | "meta" | "frame" | "frameset" | "applet" => {
            Action::Detach
        }
        "iframe" | "object" | "embed" => embed_link(element, base_url),
        _ => Action::CleanAttributes,
    }
}

/// Delimited LaTeX for the two MathJax script types. `None` for any other script.
fn math_script(node: NodeRef<'_, Node>, script: &Element) -> Option<String> {
    let delimiter = match script.attr("type")? {
        "math/tex" => "$",
        "math/tex; mode=display" => "$$",
        _ => return None,
    };
    let tex = ElementRef::wrap(node)?.text().collect::<String>();
    Some(format!("{delimiter}{tex}{delimiter}"))
}

/// A titled link to an HTTP(S) `src` or `data` source. Other embeds are removed.
fn embed_link(embed: &Element, base_url: &Url) -> Action {
    let source = embed
        .attr("src")
        .or_else(|| embed.attr("data"))
        .and_then(|source| web_url(base_url, source));
    match source {
        Some(href) => Action::Link {
            href,
            label: embed.attr("title").unwrap_or("Embedded media").to_owned(),
        },
        None => Action::Detach,
    }
}

fn apply(doc: &mut Html, id: NodeId, action: Action, base_url: &Url, warnings: &mut Vec<String>) {
    let Some(mut node) = doc.tree.get_mut(id) else {
        return;
    };
    match action {
        Action::Keep => {}
        Action::Detach => node.detach(),
        Action::Math(text) => {
            dom::rename_element(&mut node, "dlurl-math");
            dom::clear_attrs(&mut node);
            dom::set_text_content(&mut node, &text);
        }
        Action::Link { href, label } => {
            dom::rename_element(&mut node, "a");
            dom::clear_attrs(&mut node);
            dom::set_attr(&mut node, "href", href.as_str());
            dom::set_text_content(&mut node, &label);
        }
        Action::CleanAttributes => clean_attributes(node.value(), base_url, warnings),
    }
}

/// Remove unsafe attributes, then make each URL attribute absolute or drop it.
/// A warning names the attribute but never echoes its value.
fn clean_attributes(node: &mut Node, base_url: &Url, warnings: &mut Vec<String>) {
    let Node::Element(element) = node else {
        return;
    };
    element
        .attrs
        .retain(|name, _| !is_unsafe_attribute(&name.local));
    let image = element.name() == "img";
    element.attrs.retain(|name, value| {
        if !matches!(name.local.as_ref(), "href" | "src" | "poster") {
            return true;
        }
        match normalized_url(&name.local, value, image, base_url) {
            UrlVerdict::Keep(url) => {
                *value = url.into();
                true
            }
            UrlVerdict::Empty => false,
            UrlVerdict::Unsupported => {
                warnings.push(format!("removed unsupported or invalid {} URL", name.local));
                false
            }
        }
    });
}

/// Event handlers, inline styles, and attributes that carry markup or form targets.
fn is_unsafe_attribute(name: &str) -> bool {
    name.starts_with("on") || matches!(name, "style" | "srcdoc" | "action" | "formaction")
}

/// Outcome for one `href`, `src` or `poster` value.
#[derive(Debug, PartialEq)]
enum UrlVerdict {
    /// The absolute, serialized URL to store.
    Keep(String),
    /// A blank value: drop the attribute without a warning.
    Empty,
    /// An unparsable value or a scheme that is not allowed here: drop and warn.
    Unsupported,
}

/// Decide which URL values survive into the archive.
///
/// - `http` and `https` are allowed for every attribute.
/// - `mailto` and `tel` are allowed for `href` only.
/// - `data:image/` is allowed for the `src` of an `img` only.
/// - Every other scheme is unsupported, including `javascript`, `file` and other `data`.
///
/// Relative values resolve against `base_url`. An HTTP(S) image source loses its
/// fragment, so equal images share one download.
fn normalized_url(attribute: &str, value: &str, image: bool, base_url: &Url) -> UrlVerdict {
    let raw = value.trim();
    if raw.is_empty() {
        return UrlVerdict::Empty;
    }
    let Ok(mut url) = base_url.join(raw) else {
        return UrlVerdict::Unsupported;
    };
    let web = matches!(url.scheme(), "http" | "https");
    let image_src = image && attribute == "src";
    let contact = attribute == "href" && matches!(url.scheme(), "mailto" | "tel");
    let inline_image = image_src && raw.to_ascii_lowercase().starts_with("data:image/");
    if !(web || contact || inline_image) {
        return UrlVerdict::Unsupported;
    }
    if image_src && web {
        url.set_fragment(None);
    }
    UrlVerdict::Keep(url.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Url {
        Url::parse("https://example.com/dir/page").unwrap()
    }

    /// Classify the first node that matches, or the first comment when `css` is empty.
    fn action(html: &str, css: &str) -> Action {
        let doc = Html::parse_document(html);
        let node = if css.is_empty() {
            doc.tree
                .nodes()
                .find(|node| matches!(node.value(), Node::Comment(_)))
                .unwrap()
        } else {
            *doc.select(&selector(css).unwrap()).next().unwrap()
        };
        classify(node, &base())
    }

    #[test]
    fn each_node_kind_gets_one_action() {
        assert_eq!(action("<p>x<!-- note --></p>", ""), Action::Detach);
        assert_eq!(action("<p>x</p>", "p"), Action::CleanAttributes);
        for tag in ["head", "style", "link", "meta"] {
            assert_eq!(action("<style></style><link><meta>", tag), Action::Detach);
        }
        let doc = Html::parse_document("<p>text</p>");
        let text = doc
            .tree
            .nodes()
            .find(|node| matches!(node.value(), Node::Text(_)))
            .unwrap();
        assert_eq!(classify(text, &base()), Action::Keep);
    }

    #[test]
    fn only_recognized_math_scripts_survive() {
        let math = |kind: &str| action(&format!("<script type='{kind}'>a_b</script>"), "script");
        assert_eq!(math("math/tex"), Action::Math("$a_b$".into()));
        assert_eq!(
            math("math/tex; mode=display"),
            Action::Math("$$a_b$$".into())
        );
        for other in ["text/javascript", "application/ld+json", "math/mml", ""] {
            assert_eq!(math(other), Action::Detach, "{other}");
        }
        assert_eq!(
            action("<script>alert(1)</script>", "script"),
            Action::Detach
        );
    }

    #[test]
    fn embeds_become_links_only_with_a_web_source() {
        let link = |href: &str, label: &str| Action::Link {
            href: Url::parse(href).unwrap(),
            label: label.into(),
        };
        assert_eq!(
            action("<iframe src='/v' title='Video'></iframe>", "iframe"),
            link("https://example.com/v", "Video")
        );
        assert_eq!(
            action("<object data='doc.pdf'></object>", "object"),
            link("https://example.com/dir/doc.pdf", "Embedded media")
        );
        for html in [
            "<iframe src='javascript:alert(1)'></iframe>",
            "<iframe srcdoc='<p>x</p>'></iframe>",
            "<iframe src='data:text/html,x'></iframe>",
        ] {
            assert_eq!(action(html, "iframe"), Action::Detach, "{html}");
        }
        assert_eq!(action("<embed>", "embed"), Action::Detach);
    }

    fn verdict(attribute: &str, value: &str, image: bool) -> UrlVerdict {
        normalized_url(attribute, value, image, &base())
    }

    fn keep(url: &str) -> UrlVerdict {
        UrlVerdict::Keep(url.into())
    }

    const BLOCKED: [&str; 8] = [
        "javascript:alert(1)",
        " JavaScript:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "file:///etc/passwd",
        "vbscript:x",
        "ftp://example.com/f",
        "blob:https://example.com/id",
        "https://",
    ];

    #[test]
    fn web_urls_are_kept_for_every_attribute() {
        for attribute in ["href", "src", "poster"] {
            assert_eq!(
                verdict(attribute, " ../a?x=1&y=2 ", false),
                keep("https://example.com/a?x=1&y=2")
            );
            assert_eq!(
                verdict(attribute, "HTTP://Other.example/", false),
                keep("http://other.example/")
            );
            assert_eq!(verdict(attribute, " \n ", false), UrlVerdict::Empty);
        }
    }

    #[test]
    fn executable_and_local_schemes_are_unsupported_everywhere() {
        for attribute in ["href", "src", "poster"] {
            for blocked in BLOCKED {
                let actual = verdict(attribute, blocked, attribute == "src");
                assert_eq!(actual, UrlVerdict::Unsupported, "{attribute} {blocked}");
            }
        }
    }

    #[test]
    fn contact_schemes_are_kept_for_links_only() {
        for contact in ["mailto:a@example.com", "tel:+15550100"] {
            assert_eq!(verdict("href", contact, false), keep(contact));
            assert_eq!(verdict("src", contact, true), UrlVerdict::Unsupported);
            assert_eq!(verdict("poster", contact, false), UrlVerdict::Unsupported);
        }
    }

    #[test]
    fn inline_images_are_kept_for_img_src_only() {
        let pixel = "data:image/png;base64,AAAA";
        assert_eq!(verdict("src", pixel, true), keep(pixel));
        // The scheme is lowercased by URL parsing. The media type is left as written.
        assert_eq!(
            verdict("src", " DATA:IMAGE/PNG;base64,AAAA", true),
            keep("data:IMAGE/PNG;base64,AAAA")
        );
        assert_eq!(verdict("src", pixel, false), UrlVerdict::Unsupported);
        assert_eq!(verdict("href", pixel, true), UrlVerdict::Unsupported);
        assert_eq!(verdict("poster", pixel, false), UrlVerdict::Unsupported);
    }

    #[test]
    fn only_web_image_sources_lose_their_fragment() {
        let verdict = |attribute, image| verdict(attribute, "a.png#frag", image);
        let with = UrlVerdict::Keep("https://example.com/dir/a.png#frag".into());
        let without = UrlVerdict::Keep("https://example.com/dir/a.png".into());
        assert_eq!(verdict("src", true), without);
        assert_eq!(verdict("src", false), with);
        assert_eq!(verdict("href", true), with);
        assert_eq!(verdict("poster", false), with);
    }

    #[test]
    fn unsafe_attributes_are_named() {
        for name in [
            "onclick",
            "onerror",
            "style",
            "srcdoc",
            "action",
            "formaction",
        ] {
            assert!(is_unsafe_attribute(name), "{name}");
        }
        for name in ["href", "src", "class", "id", "title", "data-on"] {
            assert!(!is_unsafe_attribute(name), "{name}");
        }
    }

    #[test]
    fn attributes_are_cleaned_in_place_with_value_free_warnings() {
        let html = "<a href='javascript:secret()' onclick='x()' style='c' title='T'>a</a>\
                    <img src='p.png#f'><a href=''>b</a><a href='/ok'>c</a>";
        let page = PreparedPage::prepare(html, &base()).unwrap();
        assert_eq!(
            page.html().unwrap(),
            "<a title=\"T\">a</a><img src=\"https://example.com/dir/p.png\">\
             <a>b</a><a href=\"https://example.com/ok\">c</a>"
        );
        assert_eq!(page.warnings, ["removed unsupported or invalid href URL"]);
    }
}
