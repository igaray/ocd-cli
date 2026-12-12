//! Offline content-preservation and presentation regressions.
use crate::{content::PreparedPage, extraction::ExtractMode, images, markdown};
use url::Url;
fn url() -> Url {
    Url::parse("https://example.com/article").unwrap()
}
fn extract(html: &str) -> PreparedPage {
    let mut p = PreparedPage::prepare(html, &url()).unwrap();
    p.select_content(ExtractMode::Auto, None).unwrap();
    p
}

#[test]
fn selector_modes_are_explicit_and_short_articles_survive() {
    let html =
        "<nav>menu</nav><article><h1>Title</h1><p>Short.</p></article><aside>sidebar</aside>";
    let p = extract(html);
    assert!(p.html().unwrap().contains("Short."));
    assert!(!p.html().unwrap().contains("sidebar"));
    let mut full = PreparedPage::prepare(html, &url()).unwrap();
    full.select_content(ExtractMode::Full, None).unwrap();
    assert!(full.html().unwrap().contains("sidebar"));
    assert!(
        full.select_content(ExtractMode::Auto, Some(".missing"))
            .is_err()
    );
    assert!(full.select_content(ExtractMode::Auto, Some("[")).is_err());
    assert!(
        full.select_content(ExtractMode::Auto, Some("head"))
            .is_err()
    );
    let mut ambiguous = PreparedPage::prepare("<p>One</p><p>Two</p>", &url()).unwrap();
    assert!(
        ambiguous
            .select_content(ExtractMode::Auto, Some("p"))
            .is_err()
    );
}

#[test]
fn listings_and_footnotes_are_not_truncated() {
    let p = extract("<main><article>First</article><article>Second</article></main>");
    assert!(p.html().unwrap().contains("First") && p.html().unwrap().contains("Second"));
    let p = extract(
        "<article>Text <a href='#fn1'>1</a></article><aside id=fn1>Important definition</aside>",
    );
    assert!(p.html().unwrap().contains("Important definition"));
    let p = extract(
        "<article><div class=toc><p>Unique explanation</p><a href='#x'>X</a></div><h2 id=x>X</h2></article>",
    );
    assert!(p.html().unwrap().contains("Unique explanation"));
}

#[test]
fn static_images_recover_and_deduplicate_without_rendering() {
    let p = extract(
        "<article><img data-src='real.png'><img srcset='small.png 1x,big.png 2x'><picture><source srcset='other.png 500w'><img></picture><noscript><img src='fallback.png'></noscript></article>",
    );
    let images = p.images().unwrap();
    for name in ["real.png", "big.png", "other.png", "fallback.png"] {
        assert!(
            images.iter().any(|image| image.src.ends_with(name)),
            "{name}: {images:?}"
        );
    }
    assert_eq!(
        images::best_srcset("data:image/png;base64,AAAA 1x, high.png 2x").as_deref(),
        Some("high.png")
    );
    assert_eq!(
        images::best_srcset("one.png,two.png 2x").as_deref(),
        Some("two.png")
    );
    assert_eq!(images::best_srcset("one.png NaNx,bad.png -1w"), None);
}

#[test]
fn converter_preserves_code_math_tables_and_headings() {
    let p = extract(
        "<article><h2>Section</h2><pre><code class=language-sql>select `x`\n\n\n  from t;\n</code></pre><script type='math/tex'>a_b &lt; c</script><table><tr><th>A</th><th>B</th></tr><tr><td>1</td><td>2</td><td>3</td></tr></table><table><tr><td colspan=2>merged</td></tr></table><ul><li>Item</li></ul></article>",
    );
    let md = markdown::convert(&p.html().unwrap()).unwrap();
    assert!(
        md.contains("## Section") && !md.contains("## Section ##"),
        "{md}"
    );
    assert!(
        md.contains("```sql\nselect `x`\n\n\n  from t;\n```"),
        "{md}"
    );
    assert!(
        md.contains("$a_b &lt; c$") || md.contains("$a_b < c$"),
        "{md}"
    );
    assert!(md.contains("| 1 | 2 | 3 |"), "{md}");
    assert!(
        md.contains("colspan=\"2\"") && md.contains("merged"),
        "{md}"
    );
    assert!(md.contains("- Item"), "{md}");
}

#[test]
fn technical_markup_survives_misleading_ui_classes() {
    let p = extract(
        "<head><meta property='og:title' content='SQL'><meta property='article:tag' content='sql'></head><article><h1><code>SQL</code></h1><div class='post-tags'><code>sql</code></div><pre class='comment-related-header highlight-source-sql'>keep this</pre><div class='toc'><a href='#x'>X</a><math>q</math></div><h2 id=x>X</h2></article>",
    );
    let html = p.html().unwrap();
    assert!(html.contains("<h1>") && html.contains("post-tags") && html.contains("<math>"));
    let md = markdown::convert(&html).unwrap();
    assert!(md.contains("```sql\nkeep this\n```"), "{md}");
    let inline = markdown::convert(
        "<p>Before <code>`x`</code> after.</p><p>Math <dlurl-math>$a_b$</dlurl-math> inline.</p>",
    )
    .unwrap();
    assert!(
        inline.contains("Before `` `x` `` after.") && inline.contains("Math $a_b$ inline."),
        "{inline}"
    );
    let cover = extract(
        "<head><meta property='og:image' content='/cover.png'></head><article><p>Short article.</p></article>",
    );
    assert_eq!(cover.images().unwrap().len(), 1);
    assert_eq!(
        images::best_srcset("real.png 1x,javascript:evil 2x").as_deref(),
        Some("real.png")
    );
}

/// The tracked SQL Antipatterns fixture after automatic extraction.
fn supplied_article() -> PreparedPage {
    let base =
        Url::parse("https://www.horiaconstantin.com/book-summary-sql-antipatterns/").unwrap();
    let mut page = PreparedPage::prepare(
        include_str!("../tests/fixtures/sql-antipatterns.html"),
        &base,
    )
    .unwrap();
    page.select_content(ExtractMode::Auto, None).unwrap();
    page
}

/// Reduce Markdown to plain prose. Only Markdown notation and soft wrapping
/// are removed. Technical whitespace is checked by the converter tests.
fn plain_prose(markdown: &str) -> String {
    let unescaped = markdown.replace('\\', "").replace(['<', '>'], "");
    let lines = unescaped.lines().map(|line| {
        let line = line.trim();
        line.strip_prefix("* ")
            .map_or_else(|| line.to_owned(), |item| format!("- {item}"))
    });
    crate::dom::collapse_whitespace(&lines.collect::<Vec<_>>().join(" "))
}

#[test]
fn supplied_article_drops_site_chrome_and_keeps_the_cover() {
    let page = supplied_article();
    let html = page.html().unwrap();
    for noise in [
        "SITE_MENU_NOISE",
        "SIDEBAR_NOISE",
        "FOOTER_NOISE",
        "ez-toc-container",
        "LEAKED_TRACKING",
    ] {
        assert!(!html.contains(noise), "retained {noise}");
    }
    let images = page.images().unwrap();
    assert_eq!(images.len(), 1);
    assert!(images[0].src.ends_with("cover.png"));
}

#[test]
fn supplied_article_retains_all_sections_and_normalized_prose() {
    let md = markdown::convert(&supplied_article().html().unwrap()).unwrap();
    let headings = md
        .lines()
        .filter(|line| line.starts_with("## ") || line.starts_with("### "))
        .count();
    assert_eq!(headings, 31, "{md}");
    let expected = include_str!("../tests/fixtures/sql-antipatterns.expected.md");
    let (_, article) = md.split_once("I was recently going through").unwrap();
    let article = format!("I was recently going through{article}");
    assert_eq!(plain_prose(&article), plain_prose(expected));
}

#[test]
fn supplied_article_metadata_is_retained() {
    let page = supplied_article();
    assert_eq!(
        page.metadata.tags,
        ["book summary", "sql", "tips and tricks"]
    );
    assert_eq!(
        page.metadata.published.as_deref(),
        Some("2022-09-06T10:02:45+02:00")
    );
}

#[test]
fn same_page_fragments_require_the_fetched_page_and_a_fragment() {
    use crate::extraction::same_page_fragment as fragment;
    let page = url();
    assert_eq!(
        fragment("https://example.com/article#fn1", &page).as_deref(),
        Some("fn1")
    );
    for other in [
        "https://example.com/article",
        "https://example.com/other#fn1",
        "https://example.com/article?x=1#fn1",
        "#fn1",
        "",
    ] {
        assert_eq!(fragment(other, &page), None, "{other}");
    }
}

#[test]
fn adoption_copies_the_enclosing_block_once_and_never_the_root() {
    let p = extract(
        "<article id=top>Text <a href='#n1'>1</a> <a href='#n1'>again</a> <a href='#in'>in</a>\
         <a href='#top'>top</a> <a href='#missing'>x</a><p id=in>Inside</p></article>\
         <ol><li><span id=n1>Note one</span> with context</li><li>Unreferenced</li></ol>",
    );
    let html = p.html().unwrap();
    assert_eq!(html.matches("Note one").count(), 1);
    assert!(html.contains("with context"));
    assert!(!html.contains("Unreferenced"));
    assert_eq!(html.matches("Inside").count(), 1);
    assert_eq!(html.matches("Text").count(), 1);
    // A target that encloses the root is not adopted, so the sidebar stays out.
    let p = extract(
        "<aside id=wrap><article>Text <a href='#wrap'>up</a></article><p>Sidebar</p></aside>",
    );
    assert!(!p.html().unwrap().contains("Sidebar"));
}

#[test]
fn audio_alone_is_not_content() {
    let audio = "<audio src='https://example.com/a.mp3'></audio>";
    let mut page = PreparedPage::prepare(audio, &url()).unwrap();
    let error = page.select_content(ExtractMode::Full, None).unwrap_err();
    assert!(error.to_string().contains("no usable body content"));
    // With text present, the page is usable and the audio link is still emitted.
    let p = extract(&format!("<article><p>Listen.</p>{audio}</article>"));
    assert!(
        markdown::convert(&p.html().unwrap())
            .unwrap()
            .contains("a.mp3")
    );
    // An audio-only article is not a confident root: the body is kept instead.
    let p = extract(&format!("<p>Intro</p><article>{audio}</article>"));
    assert!(p.html().unwrap().contains("Intro"));
    assert!(
        p.warnings
            .iter()
            .any(|w| w.contains("no confident article root"))
    );
}

/// Golden output for every protected element kind. It guards refactors of the
/// converter: any change to this output must be deliberate.
#[test]
fn converter_output_matches_the_golden_fixture() {
    let html = include_str!("../tests/fixtures/markdown.html");
    let expected = include_str!("../tests/fixtures/markdown.expected.md");
    let actual = format!("{}\n", markdown::convert(html).unwrap());
    if std::env::var_os("DLURL_UPDATE_GOLDEN").is_some() {
        std::fs::write("tests/fixtures/markdown.expected.md", &actual).unwrap();
    }
    assert_eq!(actual, expected);
}

/// Raw HTML kept in the archive must not depend on hash order. This needs the
/// `deterministic` feature of scraper, which stores attributes in source order.
#[test]
fn retained_html_keeps_attribute_source_order() {
    let table = "<table><tbody><tr>\
                 <td id=\"z\" colspan=\"2\" class=\"m\" title=\"t\" lang=\"en\" dir=\"ltr\" headers=\"h\">x</td>\
                 </tr></tbody></table>";
    for _ in 0..20 {
        let p = extract(&format!("<article><p>Text</p>{table}</article>"));
        let md = markdown::convert(&p.html().unwrap()).unwrap();
        assert!(md.contains(table), "{md}");
    }
}
