//! Metadata extracted before destructive DOM cleanup.
//!
//! Only Article/BlogPosting JSON-LD objects contribute article fields. Arrays and
//! `@graph` wrappers are traversed; unrelated `WebSite` objects are ignored. Invalid
//! JSON-LD produces a warning, never a failed download. Dates remain source strings
//! (no locale guessing), and no author, description, or publication date is invented.
//! Frontmatter uses JSON-encoded values, a YAML-compatible subset, rather than
//! interpolating untrusted page text into YAML syntax.

use anyhow::Result;
use scraper::{Html, Selector};
use serde_json::Value;
use std::collections::HashMap;
use url::Url;

/// Portable article metadata. Empty optional fields are omitted from frontmatter.
#[derive(Debug, Default)]
pub struct Metadata {
    /// Preferred page title; always nonempty after extraction.
    pub title: String,
    /// Author names without application-specific wikilinks.
    pub authors: Vec<String>,
    /// Original publication timestamp or date, without speculative parsing.
    pub published: Option<String>,
    /// Last-modified timestamp, distinct from publication.
    pub modified: Option<String>,
    /// Resolved HTTP(S) canonical URL; never replaces the actual fetch URL.
    pub canonical_url: Option<Url>,
    /// Article keywords/tags, not a site-wide tag cloud.
    pub tags: Vec<String>,
    /// Social image URL. Auto extraction may use it as a missing article cover.
    pub image: Option<Url>,
}

/// Compile an internal CSS selector without panicking.
pub fn selector(css: &str) -> Result<Selector> {
    Selector::parse(css).map_err(|error| anyhow::anyhow!("invalid CSS selector {css:?}: {error}"))
}

/// Resolve only HTTP(S) URLs. Used for canonical, social-image, and base URLs.
pub fn web_url(base: &Url, value: &str) -> Option<Url> {
    base.join(value.trim())
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https"))
}

/// Read original metadata without modifying the DOM.
///
/// Title priority: `OpenGraph`, Twitter, article H1, other H1, HTML title, hostname.
/// A titleless page uses the final URL hostname (or `page` without a hostname),
/// so its archive folder has a recognizable fallback rather than a generic title.
/// JSON-LD fills missing article fields. This intentionally does not implement a
/// general schema.org reference resolver or infer a title by splitting hyphens.
pub fn extract(
    doc: &Html,
    base: &Url,
    final_url: &Url,
    warnings: &mut Vec<String>,
) -> Result<Metadata> {
    let meta = MetaTags::read(doc)?;
    let mut result = from_meta_tags(doc, &meta, base)?;
    apply_json_ld(doc, &mut result, warnings)?;
    apply_dom_fallbacks(doc, &mut result)?;
    result.title = title(doc, &meta, final_url)?;
    result.canonical_url = doc
        .select(&selector("link[rel~='canonical'][href]")?)
        .find_map(|e| web_url(base, e.value().attr("href")?));
    Ok(result)
}

/// `<meta content>` values by lowercased `property` (else `name`).
/// The first nonblank value for a key wins.
struct MetaTags(HashMap<String, String>);

impl MetaTags {
    fn read(doc: &Html) -> Result<Self> {
        let mut tags = HashMap::new();
        for element in doc.select(&selector("meta[content]")?) {
            let element = element.value();
            let key = element.attr("property").or_else(|| element.attr("name"));
            let value = element.attr("content").unwrap_or("").trim();
            if let Some(key) = key
                && !value.is_empty()
            {
                tags.entry(key.to_ascii_lowercase())
                    .or_insert_with(|| value.to_owned());
            }
        }
        Ok(Self(tags))
    }

    /// Value of the first listed key that is present.
    fn first(&self, keys: &[&str]) -> Option<String> {
        keys.iter().find_map(|key| self.0.get(*key).cloned())
    }
}

/// Highest-priority source: `OpenGraph`, Twitter and plain meta tags.
fn from_meta_tags(doc: &Html, meta: &MetaTags, base: &Url) -> Result<Metadata> {
    let mut result = Metadata {
        published: meta.first(&["article:published_time", "datepublished"]),
        modified: meta.first(&["article:modified_time", "datemodified"]),
        image: meta
            .first(&["og:image", "twitter:image"])
            .and_then(|s| web_url(base, &s)),
        ..Metadata::default()
    };
    result
        .authors
        .extend(meta.first(&["author", "article:author"]));
    for tag in doc.select(&selector("meta[property='article:tag']")?) {
        if let Some(value) = tag.value().attr("content") {
            push_unique(&mut result.tags, value);
        }
    }
    Ok(result)
}

/// Fill fields that are still empty from Article JSON-LD. Invalid JSON warns.
fn apply_json_ld(doc: &Html, result: &mut Metadata, warnings: &mut Vec<String>) -> Result<()> {
    for script in doc.select(&selector("script[type='application/ld+json']")?) {
        match serde_json::from_str::<Value>(&script.inner_html()) {
            Ok(value) => visit_articles(&value, result),
            Err(error) => warnings.push(format!("could not parse article JSON-LD: {error}")),
        }
    }
    Ok(())
}

/// Lowest-priority source: article tag links, the byline and time elements.
/// Tags are merged. Author and dates are used only when still empty.
fn apply_dom_fallbacks(doc: &Html, result: &mut Metadata) -> Result<()> {
    for tag in doc.select(&selector("article a[rel~='tag']")?) {
        push_unique(&mut result.tags, &tag.text().collect::<String>());
    }
    if result.authors.is_empty() {
        result
            .authors
            .extend(text(doc, "article [rel~='author'], article .author")?);
    }
    if result.published.is_none() {
        result.published = datetime(doc, "time[itemprop='datePublished'], time.published")?;
    }
    if result.modified.is_none() {
        result.modified = datetime(doc, "time[itemprop='dateModified'], time.updated")?;
    }
    Ok(())
}

/// `OpenGraph`, Twitter, article H1, other H1, HTML title, then hostname or `page`.
fn title(doc: &Html, meta: &MetaTags, final_url: &Url) -> Result<String> {
    if let Some(title) = meta.first(&["og:title", "twitter:title"]) {
        return Ok(title);
    }
    for css in ["article h1", "h1", "title"] {
        if let Some(title) = text(doc, css)? {
            return Ok(title);
        }
    }
    Ok(final_url.host_str().unwrap_or("page").into())
}

/// Collapse visible metadata text whitespace; never applied to article/code text.
fn text(doc: &Html, css: &str) -> Result<Option<String>> {
    Ok(doc
        .select(&selector(css)?)
        .map(|e| crate::dom::collapse_whitespace(&e.text().collect::<Vec<_>>().join(" ")))
        .find(|s| !s.is_empty()))
}

/// Prefer machine-readable time attributes to locale-dependent visible dates.
fn datetime(doc: &Html, css: &str) -> Result<Option<String>> {
    Ok(doc
        .select(&selector(css)?)
        .filter_map(|e| e.value().attr("datetime"))
        .map(str::trim)
        .find(|s| !s.is_empty())
        .map(str::to_owned))
}

/// Append nonempty exact-distinct values while retaining source order.
fn push_unique(values: &mut Vec<String>, value: &str) {
    let value = value.trim();
    if !value.is_empty() && !values.iter().any(|v| v == value) {
        values.push(value.into());
    }
}

/// Visit schema wrappers only: arrays and `@graph`. Unrelated nested objects,
/// such as `mainEntity`, cannot become articles.
fn visit_articles(value: &Value, result: &mut Metadata) {
    for item in value.as_array().into_iter().flatten() {
        visit_articles(item, result);
    }
    if let Some(graph) = value.get("@graph") {
        visit_articles(graph, result);
    }
    if is_article(value) {
        apply_article(value, result);
    }
}

/// True when `@type` is, or lists, an article type. The match is case-sensitive.
fn is_article(value: &Value) -> bool {
    let named = |kind: &Value| {
        matches!(
            kind.as_str(),
            Some("Article" | "BlogPosting" | "NewsArticle")
        )
    };
    match value.get("@type") {
        Some(Value::Array(kinds)) => kinds.iter().any(named),
        Some(kind) => named(kind),
        None => false,
    }
}

/// Fill empty dates and authors from one article object, and merge its keywords.
fn apply_article(article: &Value, result: &mut Metadata) {
    if result.published.is_none() {
        result.published = string_field(article, "datePublished");
    }
    if result.modified.is_none() {
        result.modified = string_field(article, "dateModified");
    }
    if result.authors.is_empty() {
        for name in json_authors(article) {
            push_unique(&mut result.authors, name);
        }
    }
    for keyword in json_keywords(article) {
        push_unique(&mut result.tags, keyword);
    }
}

/// A trimmed, nonblank string property.
fn string_field(object: &Value, name: &str) -> Option<String> {
    object
        .get(name)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Author names. `author` is a string, an object with a string `name`, or an
/// array of either. Other shapes are skipped.
fn json_authors(article: &Value) -> Vec<&str> {
    let Some(author) = article.get("author") else {
        return Vec::new();
    };
    let authors = author
        .as_array()
        .map_or_else(|| std::slice::from_ref(author), Vec::as_slice);
    authors
        .iter()
        .filter_map(|author| {
            author
                .as_str()
                .or_else(|| author.get("name").and_then(Value::as_str))
        })
        .collect()
}

/// Keywords. `keywords` is an array of strings or one comma-separated string.
fn json_keywords(article: &Value) -> Vec<&str> {
    match article.get("keywords") {
        Some(Value::Array(keywords)) => keywords.iter().filter_map(Value::as_str).collect(),
        Some(Value::String(keywords)) => keywords.split(',').collect(),
        _ => Vec::new(),
    }
}

impl Metadata {
    /// Emit safely escaped fixed-key YAML frontmatter with actual fetch provenance.
    ///
    /// `source` is the requested URL; `final_url` records redirects. Canonical URL
    /// is an assertion from the page, not evidence that it was fetched. No template
    /// expansion or raw JSON-LD is emitted. Serialization errors propagate.
    pub fn frontmatter(&self, source: &Url, final_url: &Url) -> Result<String> {
        let mut out = String::from("---\n");
        let mut field = |key: &str, value: Value| -> Result<()> {
            out.push_str(key);
            out.push_str(": ");
            out.push_str(&serde_json::to_string(&value)?);
            out.push('\n');
            Ok(())
        };
        field("title", self.title.clone().into())?;
        field("source", source.as_str().into())?;
        field("final_url", final_url.as_str().into())?;
        field(
            "downloaded_at_unix",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_secs()
                .into(),
        )?;
        if !self.authors.is_empty() {
            field("author", serde_json::json!(self.authors))?;
        }
        for (key, value) in [
            ("published", self.published.as_deref()),
            ("modified", self.modified.as_deref()),
            (
                "canonical_url",
                self.canonical_url.as_ref().map(Url::as_str),
            ),
            ("image", self.image.as_ref().map(Url::as_str)),
        ] {
            if let Some(value) = value {
                field(key, value.into())?;
            }
        }
        if !self.tags.is_empty() {
            field("tags", serde_json::json!(self.tags))?;
        }
        out.push_str("---\n\n");
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(html: &str) -> (Metadata, Vec<String>) {
        let url = Url::parse("https://example.com/post").unwrap();
        let mut warnings = Vec::new();
        let metadata = extract(&Html::parse_document(html), &url, &url, &mut warnings).unwrap();
        (metadata, warnings)
    }

    const JSON_LD: &str = r#"<script type="application/ld+json">{"@type":"Article",
        "author":{"name":"Schema Author"},"datePublished":"2020-01-01",
        "dateModified":"2020-01-02","keywords":"schema, shared"}</script>"#;
    const DOM: &str = "<article><h1>Dom Title</h1><a rel=author>Dom Author</a>\
        <a rel=tag>dom</a><a rel=tag>shared</a>\
        <time class=published datetime=2019-01-01></time>\
        <time class=updated datetime=2019-01-02></time></article>";

    #[test]
    fn meta_tags_win_then_json_ld_then_the_dom() {
        let meta = "<meta name=author content='Meta Author'>\
            <meta property='article:published_time' content='2021-01-01'>\
            <meta property='article:tag' content='meta'>";
        let (all, _) = read(&format!("{meta}{JSON_LD}{DOM}"));
        assert_eq!(all.authors, ["Meta Author"]);
        assert_eq!(all.published.as_deref(), Some("2021-01-01"));
        assert_eq!(all.modified.as_deref(), Some("2020-01-02"));
        let (schema, _) = read(&format!("{JSON_LD}{DOM}"));
        assert_eq!(schema.authors, ["Schema Author"]);
        assert_eq!(schema.published.as_deref(), Some("2020-01-01"));
        let (dom, _) = read(DOM);
        assert_eq!(dom.authors, ["Dom Author"]);
        assert_eq!(dom.published.as_deref(), Some("2019-01-01"));
        assert_eq!(dom.modified.as_deref(), Some("2019-01-02"));
    }

    #[test]
    fn tags_merge_across_sources_in_priority_order() {
        let meta = "<meta property='article:tag' content='meta'>";
        let (metadata, _) = read(&format!("{meta}{JSON_LD}{DOM}"));
        assert_eq!(metadata.tags, ["meta", "schema", "shared", "dom"]);
    }

    #[test]
    fn meta_keys_are_case_insensitive_and_first_nonblank_wins() {
        let (metadata, _) = read(
            "<meta property='OG:Title' content='  '><meta name='og:title' content=' First '>\
             <meta property='og:title' content='Second'><meta property='twitter:title' content='T'>",
        );
        assert_eq!(metadata.title, "First");
    }

    #[test]
    fn title_falls_back_in_order() {
        let cases = [
            (
                "<title>Doc</title><h1>Any</h1><article><h1>In  Article</h1></article>",
                "In Article",
            ),
            ("<title>Doc</title><h1>Any</h1>", "Any"),
            ("<title>Doc</title>", "Doc"),
            ("<p>none</p>", "example.com"),
        ];
        for (html, expected) in cases {
            assert_eq!(read(html).0.title, expected, "{html}");
        }
    }

    #[test]
    fn invalid_json_ld_warns_and_other_sources_still_apply() {
        let broken = "<script type='application/ld+json'>{not json</script>";
        let (metadata, warnings) = read(&format!("{broken}{DOM}"));
        assert_eq!(metadata.authors, ["Dom Author"]);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].starts_with("could not parse article JSON-LD"));
    }

    fn json_ld(json: &str) -> Metadata {
        read(&format!(
            "<script type='application/ld+json'>{json}</script>"
        ))
        .0
    }

    #[test]
    fn article_types_are_found_in_arrays_and_graphs_only() {
        for json in [
            r#"{"@type":"Article","datePublished":"d"}"#,
            r#"{"@type":["Thing","BlogPosting"],"datePublished":"d"}"#,
            r#"[{"@type":"WebSite"},{"@type":"NewsArticle","datePublished":"d"}]"#,
            r#"{"@graph":[{"@type":"Person"},{"@type":"Article","datePublished":"d"}]}"#,
            r#"{"@graph":{"@graph":[[{"@type":"Article","datePublished":"d"}]]}}"#,
        ] {
            assert_eq!(json_ld(json).published.as_deref(), Some("d"), "{json}");
        }
        for json in [
            r#"{"@type":"WebSite","datePublished":"d"}"#,
            r#"{"@type":"article","datePublished":"d"}"#,
            r#"{"@type":["WebPage"],"datePublished":"d"}"#,
            r#"{"datePublished":"d"}"#,
            r#"{"@type":"WebPage","mainEntity":{"@type":"Article","datePublished":"d"}}"#,
            r#""Article""#,
        ] {
            assert_eq!(json_ld(json).published, None, "{json}");
        }
    }

    #[test]
    fn json_authors_accept_strings_objects_and_arrays() {
        let authors =
            |author: &str| json_ld(&format!(r#"{{"@type":"Article","author":{author}}}"#)).authors;
        assert_eq!(authors(r#"" Ann ""#), ["Ann"]);
        assert_eq!(authors(r#"{"@type":"Person","name":"Ann"}"#), ["Ann"]);
        assert_eq!(
            authors(r#"["Ann",{"name":"Bob"},{"url":"x"},7,"Ann",""]"#),
            ["Ann", "Bob"]
        );
        assert_eq!(authors("null"), Vec::<String>::new());
        assert_eq!(authors(r#"{"name":["Ann"]}"#), Vec::<String>::new());
    }

    #[test]
    fn json_keywords_accept_arrays_and_comma_lists() {
        let tags = |keywords: &str| {
            json_ld(&format!(r#"{{"@type":"Article","keywords":{keywords}}}"#)).tags
        };
        assert_eq!(tags(r#"" sql , rust,,sql ""#), ["sql", "rust"]);
        assert_eq!(tags(r#"["a, b", 3, " c ", "a, b"]"#), ["a, b", "c"]);
        assert_eq!(tags("7"), Vec::<String>::new());
    }

    #[test]
    fn first_article_supplies_dates_and_authors_and_all_supply_tags() {
        let metadata = json_ld(
            r#"[{"@type":"Article","datePublished":" 2020 ","dateModified":"","author":"One","keywords":"a"},
                {"@type":"Article","datePublished":"2021","dateModified":"2022","author":"Two","keywords":"b"}]"#,
        );
        assert_eq!(metadata.published.as_deref(), Some("2020"));
        assert_eq!(metadata.modified.as_deref(), Some("2022"));
        assert_eq!(metadata.authors, ["One"]);
        assert_eq!(metadata.tags, ["a", "b"]);
    }
}
