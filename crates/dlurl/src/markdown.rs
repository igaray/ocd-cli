//! Small fidelity adapter around html2md, not a new Markdown engine.
//!
//! Opaque UUID placeholders protect code/math/complex tables from html2md's
//! global whitespace cleanup. They are restored only after normal conversion.
//! Heading and bullet normalization never touches these protected payloads.
use crate::dom;
use crate::metadata::selector;
use anyhow::Result;
use ego_tree::NodeId;
use scraper::{ElementRef, Html, Node, Selector};
use std::collections::HashSet;

/// Compiled selectors for one conversion.
struct Selectors {
    /// Every element that is rendered here and not by html2md.
    protected: Selector,
    /// Content that a GFM table cannot hold. Such tables stay HTML.
    complex_table: Selector,
    row: Selector,
    code: Selector,
    media_source: Selector,
    tex_annotation: Selector,
}

impl Selectors {
    fn new() -> Result<Self> {
        Ok(Self {
            protected: selector(
                "pre, code, samp, table, dlurl-math, math, .katex, .katex-display, mjx-container, h1,h2,h3,h4,h5,h6, video, audio",
            )?,
            complex_table: selector(
                "[rowspan], [colspan], table table, caption, pre, code, math, .katex",
            )?,
            row: selector("tr")?,
            code: selector("code")?,
            media_source: selector("source[src]")?,
            tex_annotation: selector("annotation[encoding='application/x-tex']")?,
        })
    }
}

/// Convert prepared HTML without collapsing code whitespace or merged cells.
/// Complex tables remain HTML. Simple tables are emitted as rectangular GFM.
/// Unknown math is preserved as sanitized HTML rather than guessed LaTeX.
/// Unsupported native audio/video is retained as a link when a source exists.
pub fn convert(html: &str) -> Result<String> {
    convert_with(html, &Selectors::new()?)
}

/// [`convert`] with selectors that are already compiled. Headings convert
/// their content through this function, so one page compiles selectors once.
fn convert_with(html: &str, css: &Selectors) -> Result<String> {
    let mut doc = Html::parse_document(html);
    let rendered = render_protected(&doc, css)?;
    let tokens = replace_with_tokens(&mut doc, rendered);
    let markdown = dash_bullets(&html2md::parse_html(&doc.root_element().html()));
    Ok(restore_tokens(markdown, tokens)
        .trim_matches('\n')
        .to_owned())
}

/// Render each outermost protected element. Protected elements nested inside
/// another one are rendered as part of their ancestor.
fn render_protected(doc: &Html, css: &Selectors) -> Result<Vec<(NodeId, String)>> {
    let selected: HashSet<_> = doc.select(&css.protected).map(|e| e.id()).collect();
    doc.select(&css.protected)
        .filter(|e| !e.ancestors().any(|n| selected.contains(&n.id())))
        .map(|e| Ok((e.id(), render(e, css)?)))
        .collect()
}

/// Swap each rendered element for an opaque token that html2md passes through.
fn replace_with_tokens(doc: &mut Html, rendered: Vec<(NodeId, String)>) -> Vec<(String, String)> {
    rendered
        .into_iter()
        .map(|(id, markdown)| {
            let token = format!("DLURL{}END", uuid::Uuid::now_v7().simple());
            dom::replace_with_text(doc, id, &token);
            (token, markdown)
        })
        .collect()
}

fn restore_tokens(markdown: String, tokens: Vec<(String, String)>) -> String {
    tokens
        .into_iter()
        .fold(markdown, |output, (token, rendered)| {
            output.replace(&token, &rendered)
        })
}

/// Rewrite html2md's `*` list markers as `-`, keeping each line's indentation.
fn dash_bullets(markdown: &str) -> String {
    markdown
        .lines()
        .map(|line| {
            let text = line.trim_start();
            let indent = &line[..line.len() - text.len()];
            match text.strip_prefix("* ") {
                Some(item) => format!("{indent}- {item}"),
                None => line.to_owned(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn render(element: ElementRef<'_>, css: &Selectors) -> Result<String> {
    let tag = element.value().name();
    Ok(match tag {
        "pre" => render_pre(element, css),
        "code" | "samp" => render_inline_code(&element.text().collect::<String>()),
        "table" => render_table(element, css),
        "dlurl-math" => render_tex(element.text().collect()),
        "video" | "audio" => render_media(element, css),
        _ => match heading_level(tag) {
            Some(level) => render_heading(element, level, css)?,
            // math, .katex, .katex-display and mjx-container.
            None => render_math(element, css),
        },
    })
}

fn heading_level(tag: &str) -> Option<usize> {
    ["h1", "h2", "h3", "h4", "h5", "h6"]
        .iter()
        .position(|name| *name == tag)
        .map(|index| index + 1)
}

/// A run of backticks longer than any run in the text, and at least `minimum` long.
fn backtick_fence(text: &str, minimum: usize) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    "`".repeat(minimum.max(longest + 1))
}

/// Text of a `pre` element with exact whitespace. Each `br` becomes a newline.
fn pre_text(pre: ElementRef<'_>) -> String {
    let mut code = String::new();
    for node in pre.descendants() {
        match node.value() {
            Node::Text(text) => code.push_str(text),
            Node::Element(element) if element.name() == "br" => code.push('\n'),
            _ => {}
        }
    }
    code
}

/// Language hint from `data-language`, else from a class on the `pre` or its `code`.
/// A hint with characters outside `[A-Za-z0-9+_-]` is dropped.
fn code_language(pre: ElementRef<'_>, css: &Selectors) -> String {
    let from_class = || {
        std::iter::once(pre)
            .chain(pre.select(&css.code))
            .flat_map(|e| e.value().classes())
            .find_map(|class| {
                class
                    .strip_prefix("language-")
                    .or_else(|| class.strip_prefix("highlight-source-"))
                    .or_else(|| class.strip_prefix("highlight-text-"))
            })
    };
    pre.value()
        .attr("data-language")
        .or_else(from_class)
        .filter(|s| {
            s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-_".contains(c))
        })
        .unwrap_or_default()
        .to_owned()
}

fn render_pre(pre: ElementRef<'_>, css: &Selectors) -> String {
    let code = pre_text(pre);
    let language = code_language(pre, css);
    let fence = backtick_fence(&code, 3);
    let newline = if code.ends_with('\n') { "" } else { "\n" };
    format!("\n\n{fence}{language}\n{code}{newline}{fence}\n\n")
}

/// Inline code span. Padding is added where CommonMark would otherwise strip
/// or misread the edges: a leading or trailing backtick, or spaces on both sides.
fn render_inline_code(text: &str) -> String {
    let fence = backtick_fence(text, 1);
    let spaced = text.starts_with(' ') && text.ends_with(' ') && !text.trim().is_empty();
    let padding = if text.starts_with('`') || text.ends_with('`') || spaced {
        " "
    } else {
        ""
    };
    format!("{fence}{padding}{text}{padding}{fence}")
}

fn render_table(table: ElementRef<'_>, css: &Selectors) -> String {
    if table.select(&css.complex_table).next().is_some() {
        return format!("\n\n{}\n\n", table.html());
    }
    let rows = table_rows(table, css);
    if rows.is_empty() {
        return table.html();
    }
    gfm_table(rows)
}

/// Cell Markdown per row. Rows without `td`/`th` cells are skipped.
fn table_rows(table: ElementRef<'_>, css: &Selectors) -> Vec<Vec<String>> {
    table
        .select(&css.row)
        .map(|row| {
            row.children()
                .filter_map(ElementRef::wrap)
                .filter(|cell| matches!(cell.value().name(), "td" | "th"))
                .map(table_cell)
                .collect::<Vec<_>>()
        })
        .filter(|row| !row.is_empty())
        .collect()
}

fn table_cell(cell: ElementRef<'_>) -> String {
    html2md::parse_html(&cell.inner_html())
        .replace('|', "\\|")
        .replace('\n', "<br>")
}

/// Rectangular GFM table. The first row is the header. Short rows are padded
/// so that no trailing cell is lost.
fn gfm_table(rows: Vec<Vec<String>>) -> String {
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    let line = |cells: &[String]| format!("| {} |\n", cells.join(" | "));
    let mut output = String::from("\n\n");
    for (index, mut row) in rows.into_iter().enumerate() {
        row.resize(width, String::new());
        output.push_str(&line(&row));
        if index == 0 {
            output.push_str(&line(&vec!["---".to_owned(); width]));
        }
    }
    output.push('\n');
    output
}

/// Open ATX heading. The heading's own content is converted recursively.
fn render_heading(heading: ElementRef<'_>, level: usize, css: &Selectors) -> Result<String> {
    let content = convert_with(&heading.inner_html(), css)?;
    Ok(format!("\n\n{} {content}\n\n", "#".repeat(level)))
}

/// Prepared LaTeX payload. Display math gets its own block.
fn render_tex(text: String) -> String {
    if text.starts_with("$$") {
        format!("\n\n{text}\n\n")
    } else {
        text
    }
}

/// Source link, optional poster image and converted fallback content.
/// Media without a source stays HTML.
fn render_media(media: ElementRef<'_>, css: &Selectors) -> String {
    let source = media.value().attr("src").or_else(|| {
        media
            .select(&css.media_source)
            .next()
            .and_then(|source| source.value().attr("src"))
    });
    let Some(source) = source else {
        return media.html();
    };
    let tag = media.value().name();
    let fallback = html2md::parse_html(&media.inner_html());
    let poster = media
        .value()
        .attr("poster")
        .map(|poster| format!("![Media poster](<{poster}>)\n\n"))
        .unwrap_or_default();
    format!("\n\n{poster}[{tag}](<{source}>)\n\n{fallback}\n\n")
}

/// LaTeX from a TeX annotation. Math without one stays HTML: no formula is guessed.
fn render_math(math: ElementRef<'_>, css: &Selectors) -> String {
    let Some(annotation) = math.select(&css.tex_annotation).next() else {
        return math.html();
    };
    let latex = annotation.text().collect::<String>();
    let display = math.value().classes().any(|class| class == "katex-display")
        || math.value().attr("display") == Some("block");
    if display {
        format!("\n\n$${latex}$$\n\n")
    } else {
        format!("${latex}$")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fences_exceed_the_longest_backtick_run() {
        assert_eq!(backtick_fence("plain", 3), "```");
        assert_eq!(backtick_fence("a ``` b", 3), "````");
        assert_eq!(backtick_fence("a ` b `` c", 1), "```");
        assert_eq!(backtick_fence("", 1), "`");
    }

    #[test]
    fn inline_code_is_padded_only_when_needed() {
        assert_eq!(render_inline_code("x"), "`x`");
        assert_eq!(render_inline_code("`x`"), "`` `x` ``");
        assert_eq!(render_inline_code(" x "), "`  x  `");
        assert_eq!(render_inline_code(" x"), "` x`");
        assert_eq!(render_inline_code("  "), "`  `");
    }

    #[test]
    fn bullets_become_dashes_and_other_lines_stay() {
        let input = "* one\n  * nested\n\\* escaped\n*emphasis*\n\ttext * star\n";
        assert_eq!(
            dash_bullets(input),
            "- one\n  - nested\n\\* escaped\n*emphasis*\n\ttext * star"
        );
    }

    #[test]
    fn tables_are_rectangular() {
        let rows = vec![
            vec!["A".to_owned(), "B".to_owned()],
            vec!["1".to_owned(), "2".to_owned(), "3".to_owned()],
            vec!["x".to_owned()],
        ];
        assert_eq!(
            gfm_table(rows),
            "\n\n| A | B |  |\n| --- | --- | --- |\n| 1 | 2 | 3 |\n| x |  |  |\n\n"
        );
    }

    #[test]
    fn heading_levels_and_code_languages() {
        assert_eq!(heading_level("h1"), Some(1));
        assert_eq!(heading_level("h6"), Some(6));
        for other in ["hr", "h7", "h", "math"] {
            assert_eq!(heading_level(other), None, "{other}");
        }
        let css = Selectors::new().unwrap();
        let language = |html: &str| {
            let doc = Html::parse_fragment(html);
            let pre = doc.select(&selector("pre").unwrap()).next().unwrap();
            code_language(pre, &css)
        };
        assert_eq!(
            language("<pre data-language=sql class=language-rust>"),
            "sql"
        );
        assert_eq!(language("<pre><code class='x language-c++'>"), "c++");
        assert_eq!(
            language("<pre class=highlight-text-html-basic>"),
            "html-basic"
        );
        assert_eq!(language("<pre class='language-bad!'>"), "");
        assert_eq!(language("<pre>"), "");
    }
}
