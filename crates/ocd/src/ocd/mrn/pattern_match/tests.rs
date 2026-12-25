//! Tests for the pattern match instruction as a whole: a name, a match
//! pattern and a replace pattern give a new name.

use crate::ocd::mrn::interpreter::{Interpreter, SystemEffects, WorkingFile};
use crate::ocd::mrn::name::Name;
use crate::ocd::mrn::pattern_match::match_pattern::MatchPattern;
use crate::ocd::mrn::pattern_match::replace_pattern;
use crate::ocd::options::Verbosity;
use crate::ocd::output::Output;

fn test_pattern(
    index: usize,
    filename: &str,
    match_pattern_str: &str,
    replace_pattern_str: &str,
    expected: &str,
) {
    let match_pattern = MatchPattern::parse(match_pattern_str).unwrap();
    let replace_pattern =
        replace_pattern::parse(replace_pattern_str, match_pattern.florb_count()).unwrap();
    let result = super::apply(
        &mut Interpreter {
            output: &Output::new(Verbosity::Silent),
            effects: &mut SystemEffects,
        },
        index,
        &WorkingFile {
            source: filename.into(),
            name: Name {
                stem: filename.into(),
                extension: None,
            },
        },
        &match_pattern,
        &replace_pattern,
    )
    .unwrap();
    assert_eq!(expected, result);
}

/// The replacement used to be built anyway, from no captures: a pattern
/// without florbs gave every file the same name.
#[test]
fn a_pattern_that_does_not_match_keeps_the_name() {
    test_pattern(0, "alpha", "foo", "bar", "alpha");
    test_pattern(0, "alpha", "{N}", "x{1}", "alpha");
    test_pattern(0, "alpha", "{A} {N}", "{2} {1}", "alpha");
    test_pattern(3, "alpha", "foo", "{sng}-{rng}", "alpha");
}

/// A florb does not search inside the name: the pattern is the whole name.
#[test]
fn a_pattern_must_match_the_whole_name() {
    test_pattern(0, "alpha beta", "alpha", "x", "alpha beta");
    test_pattern(0, "alpha beta", "beta", "x", "alpha beta");
    test_pattern(0, "alpha beta", "alpha {A}", "{1}", "beta");
    test_pattern(0, "foo", "foo", "bar", "bar");
}

/// The file is not read when the pattern does not match.
#[test]
fn an_unmatched_pattern_does_not_run_the_sha_generator() {
    test_pattern(0, "no such file", "foo", "{sha}", "no such file");
}

#[test]
fn pattern_match_1() {
    test_pattern(0, "aa bb", "{X} {X}", "{2} {1}", "bb aa");
}

#[test]
fn pattern_match_2() {
    test_pattern(
        0,
        "Dave Brubeck - 01. Take five",
        "{X} - {N}. {X}",
        "{1} {2} {3}",
        "Dave Brubeck 01 Take five",
    );
}

#[test]
fn pattern_match_3() {
    test_pattern(
        0,
        "Bahia Blanca, 21 October 2019",
        "{X}, {D}",
        "{2} {1}",
        "2019-10-21 Bahia Blanca",
    );
}

#[test]
fn pattern_match_4() {
    test_pattern(
        0,
        "Foo 123 B_a_r",
        "{A} {N} {X}",
        "{3} {2} {1}",
        "B_a_r 123 Foo",
    );
}

#[test]
fn pattern_match_5() {
    test_pattern(
        0,
        "Bahia Blanca, 21 October 2019, FooBarBaz",
        "{X}, {D}, {X}",
        "{2} {1} {3}",
        "2019-10-21 Bahia Blanca FooBarBaz",
    );
}

#[test]
fn date_florb_is_zero_padded() {
    test_pattern(
        0,
        "Bahia Blanca, 3 March 2021",
        "{X}, {D}",
        "{2} {1}",
        "2021-03-03 Bahia Blanca",
    );
}

#[test]
fn sha_digest_is_the_first_64_characters() {
    let digest = "a".repeat(64);
    let stdout = format!("{digest}  some file.txt\n");
    assert_eq!(super::sha_digest(stdout.as_bytes()).unwrap(), digest);
}

#[test]
fn sha_digest_rejects_short_output() {
    assert!(super::sha_digest(b"abc").is_err());
    assert!(super::sha_digest(b"").is_err());
}

/// A zero in the replacement used to be dropped: this gave `S1E07`.
#[test]
fn literal_digits_and_punctuation_reach_the_new_name() {
    test_pattern(0, "7", "{N}", "S01E0{1}", "S01E07");
    test_pattern(0, "a b", "{A} {A}", "{2}.{1} (x)", "b.a (x)");
    test_pattern(0, "a", "{A}", "{{{1}}}", "{a}");
}

#[test]
fn sequential_numbers_follow_the_file_index() {
    test_pattern(0, "a", "{A}", "{sng}", "1");
    test_pattern(4, "a", "{A}", "{1}-{sng10+5,4}", "a-0030");
}

#[test]
fn random_numbers_are_in_range_and_padded() {
    test_pattern(0, "a", "{A}", "{rng7-7,3}", "007");
    test_pattern(0, "a", "{A}", "{rng0-0}", "0");
}
