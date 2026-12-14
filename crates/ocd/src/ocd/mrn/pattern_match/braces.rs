//! The brace syntax that the match pattern and the replace pattern share.
//!
//! Text outside braces is literal. `{...}` is a group, whose meaning the
//! caller decides. `{{` and `}}` are a literal `{` and `}`.

use std::fmt;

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

impl fmt::Display for PatternError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "the pattern is empty"),
            Self::Unclosed { at } => write!(
                f,
                "`{{` at character {at} has no `}}`; write `{{{{` for a literal brace"
            ),
            Self::Unopened { at } => write!(
                f,
                "`}}` at character {at} has no `{{`; write `}}}}` for a literal brace"
            ),
            Self::UnknownFlorb { text, at } => write!(
                f,
                "unknown florb `{{{text}}}` at character {at}; \
                 the florbs are {{A}}, {{N}}, {{X}} and {{D}}"
            ),
            Self::NoSuchFlorb { index, at, count } => {
                let florbs = match count {
                    0 => "no florbs".to_string(),
                    1 => "1 florb".to_string(),
                    _ => format!("{count} florbs"),
                };
                write!(
                    f,
                    "no florb `{{{index}}}` at character {at}: the match pattern has {florbs}, \
                     numbered from 1"
                )
            }
            Self::InvalidGroup { text, at, expected } => write!(
                f,
                "cannot read `{{{text}}}` at character {at}; expected {expected}"
            ),
            Self::Regex(reason) => write!(f, "{reason}"),
        }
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
    fn errors_say_how_to_write_a_literal_brace() {
        assert_eq!(
            PatternError::Unclosed { at: 3 }.to_string(),
            "`{` at character 3 has no `}`; write `{{` for a literal brace"
        );
        assert_eq!(
            PatternError::Unopened { at: 2 }.to_string(),
            "`}` at character 2 has no `{`; write `}}` for a literal brace"
        );
        let unknown = PatternError::UnknownFlorb {
            text: "Q".to_string(),
            at: 1,
        };
        assert_eq!(
            unknown.to_string(),
            "unknown florb `{Q}` at character 1; the florbs are {A}, {N}, {X} and {D}"
        );
    }
}
