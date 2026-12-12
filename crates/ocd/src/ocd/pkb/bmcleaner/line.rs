//! The lines of a bookmark file: classification and rendering.

use regex::Regex;

pub(super) const LINK_PATTERN: &str = r"^(?P<header> *\- )(?:(?P<bare>https\://.*)|\[\]\((?P<empty>.*)\)|\[(?P<title>.*)\]\((?P<titled>.*)\)|\[\[(?P<reference>.*)\]\[(?P<reference_title>.*)\]\]|(?P<other>.*))$";

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Line {
    Text {
        content: String,
    },
    UntitledLink {
        index: usize,
        header: String,
        link: String,
    },
    TitledLink {
        header: String,
        link: String,
        title: String,
    },
}

pub(super) fn classify_line(regex: &Regex, index: usize, content: String) -> Line {
    let Some(captures) = regex.captures(&content) else {
        return Line::Text { content };
    };
    let header = captures
        .name("header")
        .map_or("", |value| value.as_str())
        .to_owned();

    if let Some(link) = captures.name("bare").or_else(|| captures.name("empty")) {
        Line::UntitledLink {
            index,
            header,
            link: link.as_str().to_owned(),
        }
    } else if let (Some(title), Some(link)) = (captures.name("title"), captures.name("titled")) {
        Line::TitledLink {
            header,
            link: link.as_str().to_owned(),
            title: title.as_str().to_owned(),
        }
    } else if let (Some(link), Some(title)) =
        (captures.name("reference"), captures.name("reference_title"))
    {
        Line::TitledLink {
            header,
            link: link.as_str().to_owned(),
            title: title.as_str().to_owned(),
        }
    } else {
        Line::Text { content }
    }
}

pub(super) fn render_line(line: &Line) -> String {
    match line {
        Line::Text { content } => content.clone(),
        Line::UntitledLink { header, link, .. } => {
            format!("{header}[Unknown title]({link})")
        }
        Line::TitledLink {
            header,
            link,
            title,
        } => format!("{header}[{title}]({link})"),
    }
}
