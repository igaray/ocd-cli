//! The replace side of `p '<match>' '<replace>'`.
//!
//! A replace pattern is literal text and groups in braces. A group is a florb
//! number or a generator:
//!
//! | Group | Meaning |
//! |---|---|
//! | `{1}`, `{2}`, ... | The text that the florb with that number captured. |
//! | `{sha}` | The SHA-256 digest of the file. |
//! | `{sng}` | A sequential number. `{sngS+T,P}` starts at `S`, steps by `T` and pads to `P` digits; each part is optional. |
//! | `{rng}` | A random number. `{rngS-E,P}` is from `S` to `E`, both included, padded to `P` digits; `{rngE,P}` starts at 1; each part is optional. |
//!
//! All text outside braces is literal, digits and punctuation included.

use crate::ocd::mrn::pattern_match::braces::PatternError;
use crate::ocd::mrn::pattern_match::braces::Segment;
use crate::ocd::mrn::pattern_match::braces::segments;
use crate::ocd::mrn::program::ReplacePattern;
use crate::ocd::mrn::program::ReplacePatternComponent;

/// What a group that is none of the known ones should have been.
const ANY_GROUP: &str = "a florb number such as {1}, or {sha}, {sng} or {rng}";
/// The forms of the sequential number generator.
const SNG_FORMS: &str = "{sng}, {sngS}, {sng+T} or {sngS+T}, each with an optional ,P, \
                         where S, T and P are numbers";
/// The forms of the random number generator.
const RNG_FORMS: &str = "{rng}, {rngE} or {rngS-E}, each with an optional ,P, \
                         where S, E and P are numbers";

/// What a padding above the limit should have been.
const PADDING_LIMIT: &str = "a padding of at most 255";
/// What an empty random range should have been.
const RNG_RANGE: &str = "a range that starts at or below its end; without S it starts at 1";

/// The largest padding. A longer file name is refused by common filesystems.
const MAX_PADDING: usize = 255;

/// Parses `source`, the replace pattern of a match pattern with `florbs`
/// florbs. Generator names ignore case.
///
/// Everything that can be wrong with a replace pattern is found here, so
/// applying a parsed one cannot fail because of how it was written.
pub fn parse(source: &str, florbs: usize) -> Result<ReplacePattern, PatternError> {
    if source.is_empty() {
        return Err(PatternError::Empty);
    }
    let mut components = Vec::new();
    for segment in segments(source)? {
        components.push(match segment {
            Segment::Literal(text) => ReplacePatternComponent::Literal(text),
            Segment::Group { text, at } => match group(&text) {
                Ok(ReplacePatternComponent::Florb(index)) if index == 0 || index > florbs => {
                    return Err(PatternError::NoSuchFlorb {
                        index,
                        at,
                        count: florbs,
                    });
                }
                Ok(component) => component,
                Err(expected) => return Err(PatternError::InvalidGroup { text, at, expected }),
            },
        });
    }
    Ok(ReplacePattern { components })
}

/// The component that the text between two braces stands for. The error is
/// what was expected.
fn group(text: &str) -> Result<ReplacePatternComponent, &'static str> {
    let lower = text.to_ascii_lowercase();
    if lower == "sha" {
        Ok(ReplacePatternComponent::ShaGenerator)
    } else if let Some(arguments) = lower.strip_prefix("sng") {
        sequential(arguments)
    } else if let Some(arguments) = lower.strip_prefix("rng") {
        random(arguments)
    } else if lower.is_empty() || !lower.bytes().all(|byte| byte.is_ascii_digit()) {
        Err(ANY_GROUP)
    } else {
        let index = lower.parse().map_err(|_| "a smaller number")?;
        Ok(ReplacePatternComponent::Florb(index))
    }
}

/// The arguments `[S][+T][,P]` of `{sng}`. Start and step default to 1.
fn sequential(arguments: &str) -> Result<ReplacePatternComponent, &'static str> {
    let (range, padding) = padded(arguments).ok_or(SNG_FORMS)?;
    let numbers = match range.split_once('+') {
        Some((start, step)) => number_or(start, 1).zip(number(step)),
        None => number_or(range, 1).zip(Some(1)),
    };
    let (start, step) = numbers.ok_or(SNG_FORMS)?;
    Ok(ReplacePatternComponent::SequentialNumberGenerator {
        start,
        step,
        padding: limited(padding)?,
    })
}

/// The arguments `[[S-]E][,P]` of `{rng}`: a number from `S` to `E`, both
/// included. The default is from 1 to 100.
fn random(arguments: &str) -> Result<ReplacePatternComponent, &'static str> {
    let (range, padding) = padded(arguments).ok_or(RNG_FORMS)?;
    let numbers = match range.split_once('-') {
        Some((start, end)) => number(start).zip(number(end)),
        None => Some(1).zip(number_or(range, 100)),
    };
    let (start, end) = numbers.ok_or(RNG_FORMS)?;
    if start > end {
        return Err(RNG_RANGE);
    }
    Ok(ReplacePatternComponent::RandomNumberGenerator {
        start,
        end,
        padding: limited(padding)?,
    })
}

/// `padding`, when it is within the limit.
const fn limited(padding: usize) -> Result<usize, &'static str> {
    if padding > MAX_PADDING {
        return Err(PADDING_LIMIT);
    }
    Ok(padding)
}

/// Splits the padding `,P` off the end of generator arguments. No padding is
/// a padding of 0.
fn padded(arguments: &str) -> Option<(&str, usize)> {
    match arguments.split_once(',') {
        Some((range, padding)) => Some((range, number(padding)?)),
        None => Some((arguments, 0)),
    }
}

/// A number that may be left out: no text is `default`.
fn number_or(text: &str, default: usize) -> Option<usize> {
    if text.is_empty() {
        Some(default)
    } else {
        number(text)
    }
}

/// `text` as a number: digits only, and it must fit.
fn number(text: &str) -> Option<usize> {
    let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    digits.then(|| text.parse().ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ReplacePatternComponent::Florb;
    use ReplacePatternComponent::ShaGenerator;

    /// Parses for a match pattern that has twelve florbs.
    fn parse(source: &str) -> Result<ReplacePattern, PatternError> {
        super::parse(source, 12)
    }

    fn components(source: &str) -> Vec<ReplacePatternComponent> {
        parse(source).unwrap().components
    }

    fn literal(text: &str) -> ReplacePatternComponent {
        ReplacePatternComponent::Literal(text.to_string())
    }

    const fn sng(start: usize, step: usize, padding: usize) -> ReplacePatternComponent {
        ReplacePatternComponent::SequentialNumberGenerator {
            start,
            step,
            padding,
        }
    }

    const fn rng(start: usize, end: usize, padding: usize) -> ReplacePatternComponent {
        ReplacePatternComponent::RandomNumberGenerator {
            start,
            end,
            padding,
        }
    }

    /// The group that could not be read, where it is, and what was expected.
    fn invalid(source: &str) -> (String, usize, &'static str) {
        match parse(source).unwrap_err() {
            PatternError::InvalidGroup { text, at, expected } => (text, at, expected),
            other => panic!("{source}: {other:?}"),
        }
    }

    #[test]
    fn text_and_florbs_come_out_in_order() {
        assert_eq!(components("plain"), [literal("plain")]);
        assert_eq!(components("{1}"), [Florb(1)]);
        assert_eq!(
            components("str1 {1} {2} str2"),
            [
                literal("str1 "),
                Florb(1),
                literal(" "),
                Florb(2),
                literal(" str2")
            ]
        );
        assert_eq!(components("{12}{3}"), [Florb(12), Florb(3)]);
    }

    /// A run of digits used to be read as a number and printed back, which
    /// lost its leading zeros.
    #[test]
    fn digits_in_text_keep_their_leading_zeros() {
        assert_eq!(components("S01E0{1}"), [literal("S01E0"), Florb(1)]);
        assert_eq!(components("x007"), [literal("x007")]);
        assert_eq!(components("007"), [literal("007")]);
        assert_eq!(components("{1}00"), [Florb(1), literal("00")]);
    }

    /// It used to be an error, because the number did not fit.
    #[test]
    fn a_long_run_of_digits_is_text() {
        let digits = "9".repeat(40);
        assert_eq!(components(&digits), [literal(&digits)]);
    }

    /// The characters from `!` to `/` were an error, except `+`, `,` and `-`.
    #[test]
    fn punctuation_is_text() {
        for text in [
            "x.y", "a(b)", "a#b", "a!b", "$%&*/\"", "a,b+c-d", "é ü", "~^|\\",
        ] {
            assert_eq!(components(text), [literal(text)], "{text}");
        }
        assert_eq!(
            components("{1}.{2} ({3})"),
            [
                Florb(1),
                literal("."),
                Florb(2),
                literal(" ("),
                Florb(3),
                literal(")")
            ]
        );
    }

    #[test]
    fn doubled_braces_are_literal_braces() {
        assert_eq!(components("a{{b}}"), [literal("a{b}")]);
        assert_eq!(components("{{1}}"), [literal("{1}")]);
        assert_eq!(
            components("{{{1}}}"),
            [literal("{"), Florb(1), literal("}")]
        );
    }

    #[test]
    fn sha_generator() {
        assert_eq!(components("{sha}"), [ShaGenerator]);
        assert_eq!(components("x-{sha}"), [literal("x-"), ShaGenerator]);
    }

    #[test]
    fn sequential_number_generator_forms() {
        for (source, expected) in [
            ("{sng}", sng(1, 1, 0)),
            ("{sng,5}", sng(1, 1, 5)),
            ("{sng+2}", sng(1, 2, 0)),
            ("{sng+2,5}", sng(1, 2, 5)),
            ("{sng10}", sng(10, 1, 0)),
            ("{sng10,5}", sng(10, 1, 5)),
            ("{sng10+2}", sng(10, 2, 0)),
            ("{sng10+2,5}", sng(10, 2, 5)),
            ("{sng0+0,0}", sng(0, 0, 0)),
            ("{sng007}", sng(7, 1, 0)),
        ] {
            assert_eq!(components(source), [expected], "{source}");
        }
    }

    #[test]
    fn random_number_generator_forms() {
        for (source, expected) in [
            ("{rng}", rng(1, 100, 0)),
            ("{rng,5}", rng(1, 100, 5)),
            ("{rng20}", rng(1, 20, 0)),
            ("{rng20,5}", rng(1, 20, 5)),
            ("{rng10-20}", rng(10, 20, 0)),
            ("{rng10-20,5}", rng(10, 20, 5)),
        ] {
            assert_eq!(components(source), [expected], "{source}");
        }
    }

    #[test]
    fn generator_names_ignore_case() {
        assert_eq!(components("{SHA}"), [ShaGenerator]);
        assert_eq!(components("{Sng10+2,5}"), [sng(10, 2, 5)]);
        assert_eq!(components("{RNG10-20}"), [rng(10, 20, 0)]);
    }

    #[test]
    fn generators_stand_among_text() {
        assert_eq!(
            components("{1} {sng,3}-{rng5}.x"),
            [
                Florb(1),
                literal(" "),
                sng(1, 1, 3),
                literal("-"),
                rng(1, 5, 0),
                literal(".x")
            ]
        );
    }

    #[test]
    fn a_malformed_sequential_generator_is_an_error() {
        for arguments in [
            "+", ",", "1+", "+2,", "1,2,3", "a", "1+2+3", "-1", " 1", "1 ",
        ] {
            let source = format!("{{sng{arguments}}}");
            let text = format!("sng{arguments}");
            assert_eq!(invalid(&source), (text, 1, SNG_FORMS), "{source}");
        }
    }

    /// A range needs its start: `{rng-20}` is not "up to 20".
    #[test]
    fn a_malformed_random_generator_is_an_error() {
        for arguments in [
            "-20", "-20,5", "10-", "10-20-30", ",", "1,", "a", "+2", "1-2,x", "-",
        ] {
            let source = format!("{{rng{arguments}}}");
            let text = format!("rng{arguments}");
            assert_eq!(invalid(&source), (text, 1, RNG_FORMS), "{source}");
        }
    }

    /// These used to panic in the random number library.
    #[test]
    fn a_random_range_cannot_start_above_its_end() {
        for arguments in ["9-2", "0", "2-1,3", "100-99"] {
            let source = format!("{{rng{arguments}}}");
            let text = format!("rng{arguments}");
            assert_eq!(invalid(&source), (text, 1, RNG_RANGE), "{source}");
        }
        assert_eq!(components("{rng5-5}"), [rng(5, 5, 0)]);
        assert_eq!(components("{rng0-0}"), [rng(0, 0, 0)]);
        assert_eq!(components("{rng1}"), [rng(1, 1, 0)]);
    }

    #[test]
    fn padding_has_a_limit() {
        assert_eq!(components("{sng,255}"), [sng(1, 1, 255)]);
        assert_eq!(components("{rng,255}"), [rng(1, 100, 255)]);
        for group in ["sng,256", "rng,256", "sng1+1,99999999999", "rng1-2,1000"] {
            let source = format!("{{{group}}}");
            assert_eq!(invalid(&source), (group.to_string(), 1, PADDING_LIMIT));
        }
    }

    /// A number that the match pattern does not have used to give no text.
    #[test]
    fn a_florb_number_must_be_one_of_the_match_pattern() {
        let error = |source: &str, florbs| super::parse(source, florbs).unwrap_err();
        let no_such = |index, at, count| PatternError::NoSuchFlorb { index, at, count };
        assert_eq!(
            super::parse("{1}{2}", 2).unwrap().components,
            [Florb(1), Florb(2)]
        );
        assert_eq!(error("{3}", 2), no_such(3, 1, 2));
        assert_eq!(error("{1} x{0}", 2), no_such(0, 6, 2));
        assert_eq!(error("{1}", 0), no_such(1, 1, 0));
        assert_eq!(super::parse("plain {sng}", 0).unwrap().components.len(), 2);
        assert_eq!(
            error("x{9}y", 1).to_string(),
            "no florb `{9}` at character 2: the match pattern has 1 florb, numbered from 1"
        );
        assert_eq!(
            error("{1}", 0).to_string(),
            "no florb `{1}` at character 1: the match pattern has no florbs, numbered from 1"
        );
        assert_eq!(
            error("{0}", 3).to_string(),
            "no florb `{0}` at character 1: the match pattern has 3 florbs, numbered from 1"
        );
    }

    #[test]
    fn an_unknown_group_is_an_error() {
        for text in ["wtf", "", "A", "N", "1a", "-1", "+1", " 1", "shaX", "1,2"] {
            let source = format!("ab{{{text}}}");
            assert_eq!(
                invalid(&source),
                (text.to_string(), 3, ANY_GROUP),
                "{source}"
            );
        }
    }

    #[test]
    fn a_number_that_does_not_fit_is_an_error() {
        let digits = "9".repeat(40);
        let source = format!("{{{digits}}}");
        assert_eq!(invalid(&source), (digits.clone(), 1, "a smaller number"));
        assert_eq!(
            invalid(&format!("{{sng{digits}}}")),
            (format!("sng{digits}"), 1, SNG_FORMS)
        );
    }

    #[test]
    fn a_pattern_that_cannot_be_read_is_an_error() {
        assert_eq!(parse("").unwrap_err(), PatternError::Empty);
        assert_eq!(parse("a{1").unwrap_err(), PatternError::Unclosed { at: 2 });
        assert_eq!(parse("{1}}").unwrap_err(), PatternError::Unopened { at: 4 });
        assert_eq!(parse("a{b").unwrap_err(), PatternError::Unclosed { at: 2 });
    }

    #[test]
    fn the_error_names_the_group_and_what_was_expected() {
        assert_eq!(
            parse("x{rng-20}").unwrap_err().to_string(),
            "cannot read `{rng-20}` at character 2; expected {rng}, {rngE} or {rngS-E}, \
             each with an optional ,P, where S, E and P are numbers"
        );
        assert_eq!(
            parse("{wtf}").unwrap_err().to_string(),
            "cannot read `{wtf}` at character 1; expected a florb number such as {1}, \
             or {sha}, {sng} or {rng}"
        );
    }
}
