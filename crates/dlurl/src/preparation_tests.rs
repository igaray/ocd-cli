//! Offline regression tests for the preparation stage, before network or rumdl.
use crate::{content::PreparedPage, metadata};
use scraper::Html;
use std::collections::HashMap;
use url::Url;

fn url() -> Url {
    Url::parse("https://example.com/posts/page").unwrap()
}

fn prepared_fixture() -> PreparedPage {
    PreparedPage::prepare(include_str!("../tests/fixtures/preparation.html"), &url()).unwrap()
}

#[test]
fn preparation_reads_metadata_before_cleanup() {
    let page = prepared_fixture();
    assert_eq!(page.metadata.title, "Article: SQL & Rust");
    assert_eq!(page.metadata.authors, ["Horia"]);
    assert_eq!(page.metadata.published.as_deref(), Some("2022-09-06"));
    assert_eq!(page.metadata.modified.as_deref(), Some("2022-09-09"));
    assert_eq!(page.metadata.tags, ["sql", "book summary"]);
    assert_eq!(
        page.metadata.canonical_url.as_ref().unwrap().as_str(),
        "https://example.com/article"
    );
}

#[test]
fn preparation_preserves_authored_structures() {
    let html = prepared_fixture().html().unwrap();
    for wanted in [
        "Important introduction",
        "Useful caption",
        "Important footnote",
        "language-html",
        "keep whitespace",
        "$",
        "x^2 + y^2",
        "Preserve attribution",
        "Preserve until article selection",
        "https://example.com/reference",
        "https://example.com/assets/#note",
    ] {
        assert!(html.contains(wanted), "missing {wanted}: {html}");
    }
    assert!(html.contains("&lt;script&gt;literal example&lt;/script&gt;"));
    assert!(html.contains("https://example.com/lecture"));
}

#[test]
fn preparation_removes_executable_and_non_content_markup() {
    let html = prepared_fixture().html().unwrap();
    for unwanted in [
        "LEAKED_HEAD",
        "LEAKED_BODY",
        "@graph",
        "<script",
        "<style",
        "onclick",
        "srcdoc",
        "<iframe",
        "javascript:",
    ] {
        assert!(!html.contains(unwanted), "retained {unwanted}: {html}");
    }
}

#[test]
fn attributes_are_normalized_deduplicated_and_rewritten() {
    let mut page =
        PreparedPage::prepare(include_str!("../tests/fixtures/preparation.html"), &url()).unwrap();
    let images = page.images().unwrap();
    assert_eq!(images.len(), 2);
    let mut replacements = HashMap::new();
    replacements.insert(
        "https://example.com/assets/cover.png".to_owned(),
        "001-cover.png".to_owned(),
    );
    page.rewrite_images(&replacements).unwrap();
    let html = page.html().unwrap();
    assert_eq!(html.matches("src=\"001-cover.png\"").count(), 2);
    assert!(html.contains("https://example.com/assets/broken.png?x=1&amp;y=2"));
}

#[test]
fn malformed_metadata_warns_without_losing_body() {
    let page = PreparedPage::prepare(
        "<script type='application/ld+json'>{broken</script><h1>Short</h1><p>One sentence.</p>",
        &url(),
    )
    .unwrap();
    assert_eq!(page.metadata.title, "Short");
    assert_eq!(page.warnings.len(), 1);
    assert!(page.html().unwrap().contains("One sentence."));
}

#[test]
fn frontmatter_values_are_json_roundtrippable_yaml_values() {
    let m = metadata::Metadata {
        title: "Quoted \"title\":\n---\n日本語".into(),
        authors: vec!["A: B".into()],
        ..Default::default()
    };
    let frontmatter = m.frontmatter(&url(), &url()).unwrap();
    let fields: HashMap<_, _> = frontmatter
        .lines()
        .filter(|s| !s.is_empty() && *s != "---")
        .map(|s| {
            let (key, value) = s.split_once(": ").unwrap();
            (
                key,
                serde_json::from_str::<serde_json::Value>(value).unwrap(),
            )
        })
        .collect();
    assert_eq!(fields["title"], m.title);
    assert_eq!(fields["author"], serde_json::json!(["A: B"]));
    assert!(fields["downloaded_at_unix"].is_u64());
    assert!(!fields.contains_key("published"));
}

#[test]
fn no_metadata_has_safe_defaults_and_code_is_not_dropped() {
    let page = PreparedPage::prepare(
        "<base href=\"https://cdn.example/assets/\"><pre class=header>&lt;script&gt;code&lt;/script&gt;</pre>",
        &url(),
    )
    .unwrap();
    assert_eq!(page.metadata.title, "example.com");
    assert!(
        page.html()
            .unwrap()
            .contains("&lt;script&gt;code&lt;/script&gt;")
    );
    assert!(page.images().unwrap().is_empty());
}

#[test]
fn first_valid_base_is_used_and_non_article_schema_is_ignored() {
    let page = PreparedPage::prepare("<base href='javascript:bad'><base href='/assets/'><base href='/wrong/'><script type='application/ld+json'>{\"@type\":\"WebSite\",\"author\":\"Wrong\"}</script><img src=one.png>", &url()).unwrap();
    assert_eq!(page.base_url.as_str(), "https://example.com/assets/");
    assert_eq!(page.metadata.authors, Vec::<String>::new());
    assert_eq!(
        page.images().unwrap()[0].src,
        "https://example.com/assets/one.png"
    );
}

#[test]
fn title_precedence_and_time_fallback() {
    let mut warnings = vec![];
    let doc = Html::parse_document(
        "<title>Site</title><meta name='twitter:title' content='Twitter'><meta property='og:title' content='Preferred'><article><h1>Heading</h1><time class=published datetime='2020-01-01'>ambiguous</time><a rel=tag>sql</a></article>",
    );
    let metadata = metadata::extract(&doc, &url(), &url(), &mut warnings).unwrap();
    assert_eq!(metadata.title, "Preferred");
    assert_eq!(metadata.published.as_deref(), Some("2020-01-01"));
    assert_eq!(metadata.tags, ["sql"]);
}
