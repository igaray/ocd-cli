//! The brace syntax that the match pattern and the replace pattern share.
//!
//! Text outside braces is literal. `{...}` is a group, whose meaning the
//! caller decides. `{{` and `}}` are a literal `{` and `}`.

use std::fmt;
use std::ops::Range;

/// One part of a pattern.
#[derive(Debug, PartialEq, Eq)]
pub enum Segment {
    /// Literal text, with `{{` and `}}` already replaced by `{` and `}`.
    Literal(String),
    /// The text between `{` and `}`.
    Group {
        /// The text inside the braces.
        text: String,
        /// The position of the `{`, as a character number from 1.
        at: usize,
    },
}

/// What is wrong with a pattern. Positions are character numbers from 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatternError {
    /// The pattern has no text.
    Empty,
    /// A `{` without a `}` after it.
    Unclosed { at: usize },
    /// A `}` without a `{` before it.
    Unopened { at: usize },
    /// A group that is not a florb of the match pattern.
    UnknownFlorb { text: String, at: usize },
    /// A florb number of the replace pattern that the match pattern does not
    /// have. `count` is how many florbs the match pattern has.
    NoSuchFlorb {
        index: usize,
        at: usize,
        count: usize,
    },
    /// A group of the replace pattern that cannot be read. `expected` says
    /// what it should have been.
    InvalidGroup {
        text: String,
        at: usize,
        expected: &'static str,
    },
    /// The regular expression could not be built.
    Regex(String),
}

/// What is wrong, in a few words. Where it is wrong is [`PatternError::span`].
impl fmt::Display for PatternError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "the pattern is empty"),
            Self::Unclosed { .. } => write!(f, "`{{` has no `}}`"),
            Self::Unopened { .. } => write!(f, "`}}` has no `{{`"),
            Self::UnknownFlorb { text, .. } => write!(f, "unknown florb `{{{text}}}`"),
            Self::NoSuchFlorb { index, .. } => write!(f, "no florb `{{{index}}}`"),
            Self::InvalidGroup { text, .. } => write!(f, "cannot read `{{{text}}}`"),
            Self::Regex(reason) => write!(f, "{reason}"),
        }
    }
}

impl PatternError {
    /// What to say about the text that is wrong.
    pub fn label(&self) -> String {
        match self {
            Self::Empty => "a pattern needs text".to_string(),
            Self::Unclosed { .. } => "opened here".to_string(),
            Self::Unopened { .. } => "closed here".to_string(),
            Self::UnknownFlorb { .. } => "not a florb".to_string(),
            Self::NoSuchFlorb { count, .. } => match count {
                0 => "the match pattern has no florbs".to_string(),
                1 => "the match pattern has 1 florb".to_string(),
                _ => format!("the match pattern has {count} florbs"),
            },
            Self::InvalidGroup { .. } => "not understood".to_string(),
            Self::Regex(_) => "cannot be compiled".to_string(),
        }
    }

    /// How to put it right, when that is known.
    pub fn help(&self) -> Option<String> {
        match self {
            Self::Unclosed { .. } => Some("write `{{` for a literal `{`".to_string()),
            Self::Unopened { .. } => Some("write `}}` for a literal `}`".to_string()),
            Self::UnknownFlorb { .. } => {
                Some("the florbs are {A}, {N}, {T}, {X} and {D}".to_string())
            }
            Self::NoSuchFlorb { .. } => Some("florbs are numbered from 1".to_string()),
            Self::InvalidGroup { expected, .. } => Some(format!("expected {expected}")),
            Self::Empty | Self::Regex(_) => None,
        }
    }

    /// The bytes of `pattern` that the error is about: the brace, or the
    /// group with its braces. An error about the whole pattern has all of it.
    pub fn span(&self, pattern: &str) -> Range<usize> {
        let (at, whole_group) = match self {
            Self::Empty | Self::Regex(_) => return 0..pattern.len(),
            Self::Unclosed { at } | Self::Unopened { at } => (*at, false),
            Self::UnknownFlorb { at, .. }
            | Self::NoSuchFlorb { at, .. }
            | Self::InvalidGroup { at, .. } => (*at, true),
        };
        let start = pattern
            .char_indices()
            .nth(at.saturating_sub(1))
            .map_or(pattern.len(), |(offset, _)| offset);
        let rest = pattern.get(start..).unwrap_or_default();
        let brace = rest.chars().next().map_or(0, char::len_utf8);
        let length = match rest.find('}') {
            Some(closing) if whole_group => closing.saturating_add(1),
            _ => brace,
        };
        start..start.saturating_add(length)
    }
}

/// Splits `pattern` into literal text and groups, in order. Neighboring
/// literal text is one segment.
pub fn segments(pattern: &str) -> Result<Vec<Segment>, PatternError> {
    let mut segments = Vec::new();
    let mut literal = String::new();
    let mut chars = pattern.chars().enumerate().peekable();
    while let Some((index, character)) = chars.next() {
        let at = index.saturating_add(1);
        let doubled = chars.peek().is_some_and(|(_, next)| *next == character);
        match character {
            '{' | '}' if doubled => {
                chars.next();
                literal.push(character);
            }
            '}' => return Err(PatternError::Unopened { at }),
            '{' => {
                let mut text = String::new();
                loop {
                    match chars.next() {
                        Some((_, '}')) => break,
                        Some((_, '{')) | None => return Err(PatternError::Unclosed { at }),
                        Some((_, inside)) => text.push(inside),
                    }
                }
                if !literal.is_empty() {
                    segments.push(Segment::Literal(std::mem::take(&mut literal)));
                }
                segments.push(Segment::Group { text, at });
            }
            _ => literal.push(character),
        }
    }
    if !literal.is_empty() {
        segments.push(Segment::Literal(literal));
    }
    Ok(segments)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn literal(text: &str) -> Segment {
        Segment::Literal(text.to_string())
    }

    fn group(text: &str, at: usize) -> Segment {
        Segment::Group {
            text: text.to_string(),
            at,
        }
    }

    #[test]
    fn text_and_groups_come_out_in_order() {
        assert_eq!(segments("").unwrap(), []);
        assert_eq!(segments("plain").unwrap(), [literal("plain")]);
        assert_eq!(segments("{A}").unwrap(), [group("A", 1)]);
        assert_eq!(
            segments("a {N}-{X}.b").unwrap(),
            [
                literal("a "),
                group("N", 3),
                literal("-"),
                group("X", 7),
                literal(".b")
            ]
        );
        assert_eq!(segments("{}").unwrap(), [group("", 1)]);
    }

    #[test]
    fn doubled_braces_are_literal_braces() {
        assert_eq!(segments("{{").unwrap(), [literal("{")]);
        assert_eq!(segments("}}").unwrap(), [literal("}")]);
        assert_eq!(segments("a{{b}}c").unwrap(), [literal("a{b}c")]);
        assert_eq!(segments("{{A}}").unwrap(), [literal("{A}")]);
        assert_eq!(
            segments("{{{A}}}").unwrap(),
            [literal("{"), group("A", 3), literal("}")]
        );
    }

    #[test]
    fn positions_count_characters_not_bytes() {
        assert_eq!(segments("éé{A}").unwrap(), [literal("éé"), group("A", 3)]);
    }

    #[test]
    fn a_brace_without_its_partner_is_an_error() {
        let error = |pattern: &str| segments(pattern).unwrap_err();
        assert_eq!(error("{"), PatternError::Unclosed { at: 1 });
        assert_eq!(error("ab{N"), PatternError::Unclosed { at: 3 });
        assert_eq!(error("{a{N}"), PatternError::Unclosed { at: 1 });
        assert_eq!(error("}"), PatternError::Unopened { at: 1 });
        assert_eq!(error("{N}}"), PatternError::Unopened { at: 4 });
        assert_eq!(error("a}b"), PatternError::Unopened { at: 2 });
    }

    #[test]
    fn errors_have_a_message_a_label_and_a_hint() {
        let unknown = PatternError::UnknownFlorb {
            text: "Q".to_string(),
            at: 1,
        };
        let parts = |error: &PatternError| (error.to_string(), error.label(), error.help());
        let part = |message: &str, label: &str, help: Option<&str>| {
            (
                message.to_string(),
                label.to_string(),
                help.map(str::to_string),
            )
        };
        assert_eq!(
            parts(&PatternError::Unclosed { at: 3 }),
            part(
                "`{` has no `}`",
                "opened here",
                Some("write `{{` for a literal `{`")
            )
        );
        assert_eq!(
            parts(&PatternError::Unopened { at: 2 }),
            part(
                "`}` has no `{`",
                "closed here",
                Some("write `}}` for a literal `}`")
            )
        );
        assert_eq!(
            parts(&unknown),
            part(
                "unknown florb `{Q}`",
                "not a florb",
                Some("the florbs are {A}, {N}, {T}, {X} and {D}")
            )
        );
        assert_eq!(
            parts(&PatternError::Empty),
            part("the pattern is empty", "a pattern needs text", None)
        );
    }

    #[test]
    fn the_florb_count_reads_as_a_sentence() {
        let label = |count| {
            PatternError::NoSuchFlorb {
                index: 9,
                at: 1,
                count,
            }
            .label()
        };
        assert_eq!(label(0), "the match pattern has no florbs");
        assert_eq!(label(1), "the match pattern has 1 florb");
        assert_eq!(label(3), "the match pattern has 3 florbs");
    }

    #[test]
    fn an_error_spans_its_brace_or_its_group() {
        let pattern = "é{rng-2} x}";
        let group = PatternError::InvalidGroup {
            text: "rng-2".to_string(),
            at: 2,
            expected: "",
        };
        assert_eq!(pattern.get(group.span(pattern)), Some("{rng-2}"));
        let unopened = PatternError::Unopened { at: 11 };
        assert_eq!(pattern.get(unopened.span(pattern)), Some("}"));
        let unclosed = PatternError::Unclosed { at: 3 };
        assert_eq!("ab{N".get(unclosed.span("ab{N")), Some("{"));
        assert_eq!(PatternError::Empty.span(""), 0..0);
        assert_eq!(PatternError::Regex(String::new()).span("abc"), 0..3);
    }
}
