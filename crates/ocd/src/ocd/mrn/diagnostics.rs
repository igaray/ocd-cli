//! What is wrong with a rule string, as a compiler-style report.
//!
//! A [`Diagnostic`] is made from the error of the instruction parser. It says
//! what is wrong, points at the text in the rules that is wrong, and may add
//! a hint. [`Diagnostic::render`] draws it with `ariadne`.

use crate::ocd::mrn::lalrpop::mrn_tokens::LexicalError;
use crate::ocd::mrn::lalrpop::mrn_tokens::Token;
use ariadne::Color;
use ariadne::Config;
use ariadne::Fmt;
use ariadne::IndexType;
use ariadne::Label;
use ariadne::Report;
use ariadne::ReportKind;
use ariadne::Source;
use lalrpop_util::ParseError;
use std::ops::Range;

/// How every report starts.
const HEADING: &str = "invalid rules";
/// The name of the rule string in a report.
const SOURCE_NAME: &str = "rules";

/// One problem in a rule string.
#[derive(Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// What is wrong, in one line.
    pub message: String,
    /// The bytes of the rule string that the problem is about. An empty span
    /// is a place between two characters, or the end.
    pub span: Range<usize>,
    /// What to say about the text in `span`.
    pub label: String,
    /// How to put it right, when that is known.
    pub help: Option<String>,
}

impl Diagnostic {
    fn new(message: impl Into<String>, span: Range<usize>, label: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            span,
            label: label.into(),
            help: None,
        }
    }

    fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// The diagnostic for `error`, which parsing `input` gave.
    pub fn of(input: &str, error: ParseError<usize, Token, LexicalError>) -> Self {
        match error {
            ParseError::InvalidToken { location } => unreadable(input, location..location),
            ParseError::UnrecognizedEof { location, expected } => {
                let expected = expected_text(&expected);
                Self::new(
                    "the rules end too early",
                    location..location,
                    format!("expected {expected} here"),
                )
            }
            ParseError::UnrecognizedToken {
                token: (start, token, end),
                expected,
            } => unexpected(input, start..end, &token, &expected),
            ParseError::ExtraToken {
                token: (start, _, end),
            } => {
                let found = input.get(start..end).unwrap_or_default();
                Self::new(
                    format!("unexpected `{found}`"),
                    start..end,
                    "not expected here",
                )
            }
            ParseError::User { error } => lexical(input, error),
        }
    }

    /// The report as text, without a line break at its end. `color` adds
    /// terminal colors.
    pub fn render(&self, input: &str, color: bool) -> String {
        let config = Config::default()
            .with_color(color)
            .with_index_type(IndexType::Byte);
        let label = Label::new((SOURCE_NAME, self.span.clone()))
            .with_message(&self.label)
            .with_color(Color::Red);
        let mut report = Report::build(
            ReportKind::Custom(HEADING, Color::Red),
            (SOURCE_NAME, self.span.clone()),
        )
        .with_config(config)
        .with_message(&self.message)
        .with_label(label);
        if let Some(help) = &self.help {
            report = report.with_help(help);
        }
        let mut text = Vec::new();
        let written = report
            .finish()
            .write((SOURCE_NAME, Source::from(input)), &mut text);
        let (Ok(()), Ok(text)) = (written, String::from_utf8(text)) else {
            // The report could not be drawn: say it in one line.
            return format!("{HEADING}: {}", self.message);
        };
        // The first line is the heading. `ariadne` colors a custom heading
        // also when colors are off, so it is written here.
        let heading = if color {
            HEADING.fg(Color::Red).to_string()
        } else {
            HEADING.to_string()
        };
        let mut rendered = format!("{heading}: {}", self.message);
        for line in text.lines().skip(1) {
            rendered.push('\n');
            rendered.push_str(line.trim_end());
        }
        rendered
    }
}

/// Text that is no part of a rule.
fn unreadable(input: &str, span: Range<usize>) -> Diagnostic {
    let found = input.get(span.clone()).unwrap_or_default();
    if found.starts_with('\'') {
        return unclosed_quote(span.start);
    }
    Diagnostic::new(format!("cannot read `{found}`"), span, "not part of a rule")
}

/// A single quote at byte `start` that no other quote closes.
fn unclosed_quote(start: usize) -> Diagnostic {
    Diagnostic::new(
        "text has no closing quote",
        start..start.saturating_add(1),
        "the text starts here",
    )
    .with_help("text is written in single quotes: 'text'")
}

/// A token that the parser did not expect where it is.
fn unexpected(input: &str, span: Range<usize>, token: &Token, expected: &[String]) -> Diagnostic {
    if *token == Token::Apostrophe {
        return unclosed_quote(span.start);
    }
    let found = input.get(span.clone()).unwrap_or_default();
    let wants_text = expected.iter().any(|name| name == "\"stringvalue\"");
    let expected = expected_text(expected);
    let diagnostic = Diagnostic::new(
        format!("expected {expected}, found `{found}`"),
        span,
        format!("expected {expected}"),
    );
    match token {
        Token::Unknown(word) if wants_text => {
            diagnostic.with_help(format!("text is written in single quotes: '{word}'"))
        }
        _ => diagnostic,
    }
}

/// An error that the lexer or a grammar action reported.
fn lexical(input: &str, error: LexicalError) -> Diagnostic {
    match error {
        LexicalError::Unreadable { span } => unreadable(input, span),
        LexicalError::NumberTooLarge { span } => {
            Diagnostic::new("the number is too large", span, "does not fit")
        }
        LexicalError::DuplicateSource { span } => {
            let found = input.get(span.clone()).unwrap_or_default();
            Diagnostic::new(
                format!("duplicate date source `{found}`"),
                span,
                "already specified for this `tss`",
            )
            .with_help("list each date source at most once, in priority order")
        }
        LexicalError::DeleteRange { span, from, to } => Diagnostic::new(
            "the delete range starts after its end",
            span,
            format!("the start {from} is after the end {to}"),
        )
        .with_help("write `d <from> <to>` with <from> at or before <to>"),
        LexicalError::Pattern { side, start, error } => {
            // The pattern is the text between the quotes of its token, as
            // written: the text of the rules has no escapes.
            let inside = start.saturating_add(1);
            let closing = input
                .get(inside..)
                .and_then(|rest| rest.find('\''))
                .map_or(input.len(), |length| inside.saturating_add(length));
            let pattern = input.get(inside..closing).unwrap_or_default();
            let within = error.span(pattern);
            let span = if pattern.is_empty() {
                start..closing.saturating_add(1).min(input.len())
            } else {
                inside.saturating_add(within.start)..inside.saturating_add(within.end)
            };
            let diagnostic = Diagnostic::new(
                format!("invalid {side} pattern: {error}"),
                span,
                error.label(),
            );
            match error.help() {
                Some(help) => diagnostic.with_help(help),
                None => diagnostic,
            }
        }
        // The lexer gives these a span before the parser sees them.
        LexicalError::InvalidToken | LexicalError::InvalidInteger(_) => {
            Diagnostic::new("cannot read the rules", 0..input.len(), "invalid")
        }
    }
}

/// The terminals that the parser expected, in words. All the instruction
/// names together are "an instruction".
fn expected_text(expected: &[String]) -> String {
    let accepts = |terminal| {
        expected
            .iter()
            .any(|name| name.trim_matches('"') == terminal)
    };
    if accepts("e") && accepts("f") {
        return "a date source (`p`, `e`, `f`) or a comma".to_string();
    }
    if accepts("l") {
        return "a case (`l`, `u`, `i`, `t`, `s`, `c`) or a comma".to_string();
    }
    if accepts("n") {
        return "a separator (`n`, `s`, `p`, `u`, `d`) or a comma".to_string();
    }
    if accepts("stringvalue") && accepts("u") {
        return "text in single quotes or a separator (`d`, `p`, `s`, `u`)".to_string();
    }
    let mut parts: Vec<&str> = Vec::new();
    let mut instruction = false;
    for name in expected {
        let part = match name.trim_matches('"') {
            "index" => "a number",
            "end" => "`end`",
            "stringvalue" => "text in single quotes",
            "," => "a comma",
            _ => {
                instruction = true;
                continue;
            }
        };
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    if instruction {
        parts.insert(0, "an instruction");
    }
    match parts.split_last() {
        None => "nothing more".to_string(),
        Some((last, [])) => (*last).to_string(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests;
