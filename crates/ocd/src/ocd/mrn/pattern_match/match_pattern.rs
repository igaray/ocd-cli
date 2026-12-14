//! The match side of `p '<match>' '<replace>'`.
//!
//! A match pattern is literal text and florbs. It is parsed and compiled to a
//! regular expression once, when the rules are parsed.

use crate::ocd::date::DATE_FLORB_REGEX_STR;
use crate::ocd::date::regex_date;
use crate::ocd::mrn::pattern_match::braces::PatternError;
use crate::ocd::mrn::pattern_match::braces::Segment;
use crate::ocd::mrn::pattern_match::braces::segments;
use regex::Regex;
use std::fmt;

/// A placeholder in a match pattern. It captures part of the file name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Florb {
    /// `{A}`: one or more ASCII letters.
    Alpha,
    /// `{N}`: one or more ASCII digits.
    Number,
    /// `{X}`: any text, also none.
    Any,
    /// `{D}`: a date. The captured text is rewritten as `YYYY-MM-DD`.
    Date,
}

impl Florb {
    /// The florb that `{text}` names. Upper and lower case are the same.
    fn named(text: &str) -> Option<Self> {
        match text.to_ascii_uppercase().as_str() {
            "A" => Some(Self::Alpha),
            "N" => Some(Self::Number),
            "X" => Some(Self::Any),
            "D" => Some(Self::Date),
            _ => None,
        }
    }

    /// The regular expression of the florb, without its capture group. It
    /// must not contain a capture group of its own.
    const fn regex(self) -> &'static str {
        match self {
            Self::Alpha => "[[:alpha:]]+",
            Self::Number => "[[:digit:]]+",
            Self::Any => ".*",
            Self::Date => DATE_FLORB_REGEX_STR,
        }
    }
}

/// A compiled match pattern.
pub struct MatchPattern {
    /// The pattern as the user wrote it.
    source: String,
    /// Matches a whole name. Capture group `n` belongs to the `n`-th florb.
    regex: Regex,
    /// The florbs of the pattern, in order.
    florbs: Vec<Florb>,
}

impl MatchPattern {
    /// Parses and compiles `source`. All text outside florbs is literal.
    pub fn parse(source: &str) -> Result<Self, PatternError> {
        if source.is_empty() {
            return Err(PatternError::Empty);
        }
        let mut regex = String::from("^");
        let mut florbs = Vec::new();
        for segment in segments(source)? {
            match segment {
                Segment::Literal(text) => regex.push_str(&regex::escape(&text)),
                Segment::Group { text, at } => {
                    let florb =
                        Florb::named(&text).ok_or(PatternError::UnknownFlorb { text, at })?;
                    regex.push('(');
                    regex.push_str(florb.regex());
                    regex.push(')');
                    florbs.push(florb);
                }
            }
        }
        regex.push('$');
        let regex = Regex::new(&regex).map_err(|error| PatternError::Regex(error.to_string()))?;
        Ok(Self {
            source: source.to_string(),
            regex,
            florbs,
        })
    }

    /// How many florbs the pattern has.
    pub const fn florb_count(&self) -> usize {
        self.florbs.len()
    }

    /// The text that each florb captured in `name`, in order, or `None` when
    /// the pattern does not match the whole of `name`.
    pub fn captures(&self, name: &str) -> Option<Vec<String>> {
        let captures = self.regex.captures(name)?;
        let texts = self.florbs.iter().zip(captures.iter().skip(1));
        Some(
            texts
                .map(|(florb, capture)| {
                    let text = capture.map_or("", |capture| capture.as_str());
                    match florb {
                        Florb::Date => normalized_date(text),
                        Florb::Alpha | Florb::Number | Florb::Any => text.to_string(),
                    }
                })
                .collect(),
        )
    }
}

/// `text`, which a `{D}` florb captured, as `YYYY-MM-DD`.
fn normalized_date(text: &str) -> String {
    match regex_date(text) {
        Ok(Some(date)) => date.to_string(),
        // The florb only captures what the date finder reads.
        Ok(None) | Err(_) => text.to_string(),
    }
}

/// Two patterns are equal when they were written the same.
impl PartialEq for MatchPattern {
    fn eq(&self, other: &Self) -> bool {
        self.source == other.source
    }
}

impl Eq for MatchPattern {}

impl fmt::Debug for MatchPattern {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "MatchPattern({:?} as {:?})",
            self.source,
            self.regex.as_str()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn captures(pattern: &str, name: &str) -> Option<Vec<String>> {
        MatchPattern::parse(pattern).unwrap().captures(name)
    }

    #[expect(clippy::unnecessary_wraps, reason = "compared with `captures`")]
    fn matched(texts: &[&str]) -> Option<Vec<String>> {
        Some(texts.iter().map(ToString::to_string).collect())
    }

    #[test]
    fn florbs_capture_in_order() {
        assert_eq!(captures("{A} {N}", "track 07"), matched(&["track", "07"]));
        assert_eq!(
            captures("{N} - {X}", "12 - a b.c"),
            matched(&["12", "a b.c"])
        );
        assert_eq!(captures("plain", "plain"), matched(&[]));
    }

    #[test]
    fn florb_names_ignore_case() {
        assert_eq!(captures("{a} {n}", "track 07"), matched(&["track", "07"]));
        assert_eq!(captures("{x}", "any"), matched(&["any"]));
        assert_eq!(captures("{d}", "20240229"), matched(&["2024-02-29"]));
    }

    #[test]
    fn the_pattern_is_the_whole_name() {
        assert_eq!(captures("b", "abc"), None);
        assert_eq!(captures("{N}", "a1"), None);
        assert_eq!(captures("{N}", "1a"), None);
    }

    /// They used to match no text at all.
    #[test]
    fn alpha_and_number_need_at_least_one_character() {
        assert_eq!(captures("{A}{N}", "abc"), None);
        assert_eq!(captures("{A}{N}", "123"), None);
        assert_eq!(captures("{A}{N}", "abc123"), matched(&["abc", "123"]));
        assert_eq!(captures("a{N}", "a"), None);
    }

    #[test]
    fn the_catch_all_may_be_empty() {
        assert_eq!(captures("IMG{X}", "IMG"), matched(&[""]));
        assert_eq!(captures("{X}", ""), matched(&[""]));
        assert_eq!(captures("{A}{X}{N}", "a1"), matched(&["a", "", "1"]));
    }

    /// Only six of them used to be escaped.
    #[test]
    fn every_regex_character_is_literal_text() {
        let name = r"a.b+c*d?e|f^g$h(i)j[k]l\m #n&o~p-q";
        assert_eq!(captures(name, name), matched(&[]));
        for pattern in ["a+b", "a|b", "a*", "^a$", "a.b", r"\d", "[ab]", "(a)", "a?"] {
            assert_eq!(captures(pattern, pattern), matched(&[]), "{pattern}");
        }
        assert_eq!(captures("a+b", "aab"), None);
        assert_eq!(captures("a|b", "a"), None);
        assert_eq!(captures("a.b", "axb"), None);
        assert_eq!(captures(r"\d", "7"), None);
        assert_eq!(captures("(a){N}", "(a)7"), matched(&["7"]));
    }

    #[test]
    fn doubled_braces_match_braces() {
        assert_eq!(captures("a{{1}}", "a{1}"), matched(&[]));
        assert_eq!(captures("{{{N}}}", "{42}"), matched(&["42"]));
        assert_eq!(captures("a{{1}}", "a"), None);
    }

    #[test]
    fn a_date_florb_reads_numeric_and_named_month_dates() {
        for name in ["2024-02-29", "20240229", "2024.02.29", "2024_02_29"] {
            assert_eq!(captures("{D}", name), matched(&["2024-02-29"]), "{name}");
        }
        for name in ["29 feb 2024", "29 February 2024", "29 FEB 2024"] {
            assert_eq!(captures("{D}", name), matched(&["2024-02-29"]), "{name}");
        }
        assert_eq!(captures("{D}", "1999-12-31"), matched(&["1999-12-31"]));
    }

    #[test]
    fn a_date_florb_does_not_match_other_numbers() {
        for name in ["2024-13-01", "2024-02-32", "3024-02-29", "12345678", "feb"] {
            assert_eq!(captures("{D}", name), None, "{name}");
        }
    }

    /// Each one used to be a group named `date`, which is an error twice.
    #[test]
    fn a_pattern_may_have_several_date_florbs() {
        assert_eq!(
            captures("{D} to {D} {X}", "20240229 to 1 mar 2024 trip"),
            matched(&["2024-02-29", "2024-03-01", "trip"])
        );
    }

    /// Any captured text that held a date used to be replaced by the date.
    #[test]
    fn only_a_date_florb_rewrites_dates() {
        assert_eq!(
            captures("{X}", "holiday 2024-02-29 beach"),
            matched(&["holiday 2024-02-29 beach"])
        );
        assert_eq!(
            captures("{A} {N}", "a 20240229"),
            matched(&["a", "20240229"])
        );
        assert_eq!(
            captures("{X} {D}", "20240101 20240229"),
            matched(&["20240101", "2024-02-29"])
        );
    }

    /// The month names are matched without regard to case. That used to
    /// switch off case for the rest of the pattern too.
    #[test]
    fn text_after_a_date_florb_keeps_its_case() {
        assert_eq!(
            captures("{D} Trip", "20240229 Trip"),
            matched(&["2024-02-29"])
        );
        assert_eq!(captures("{D} Trip", "20240229 trip"), None);
        assert_eq!(captures("Trip {D}", "trip 20240229"), None);
    }

    #[test]
    fn florbs_are_counted() {
        assert_eq!(MatchPattern::parse("plain").unwrap().florb_count(), 0);
        assert_eq!(MatchPattern::parse("{A}{N} {D}").unwrap().florb_count(), 3);
        assert_eq!(MatchPattern::parse("{{A}} {X}").unwrap().florb_count(), 1);
    }

    #[test]
    fn a_pattern_that_cannot_be_read_is_an_error() {
        let error = |pattern: &str| MatchPattern::parse(pattern).unwrap_err();
        assert_eq!(error(""), PatternError::Empty);
        assert_eq!(error("a{N"), PatternError::Unclosed { at: 2 });
        assert_eq!(error("a}"), PatternError::Unopened { at: 2 });
        for (pattern, text) in [("{Q}", "Q"), ("{}", ""), ("{AA}", "AA"), ("{1}", "1")] {
            let text = text.to_string();
            assert_eq!(error(pattern), PatternError::UnknownFlorb { text, at: 1 });
        }
        assert_eq!(
            error("a {sng}"),
            PatternError::UnknownFlorb {
                text: "sng".to_string(),
                at: 3
            }
        );
    }

    #[test]
    fn patterns_compare_and_print_by_their_text() {
        let pattern = MatchPattern::parse("{N} a.b").unwrap();
        assert_eq!(pattern, MatchPattern::parse("{N} a.b").unwrap());
        assert_ne!(pattern, MatchPattern::parse("{n} a.b").unwrap());
        assert_eq!(
            format!("{pattern:?}"),
            r#"MatchPattern("{N} a.b" as "^([[:digit:]]+) a\\.b$")"#
        );
    }
}
