//! Tests for the pattern match instruction: match florbs, replace pattern
//! parsing and generators.

use crate::ocd::mrn::pattern_match::replace_pattern_lexer;
use crate::ocd::mrn::pattern_match::replace_pattern_parser;
use crate::ocd::mrn::pattern_match::replace_pattern_tokens;
use crate::ocd::mrn::pattern_match::replace_pattern_tokens::Token;
use crate::ocd::mrn::program::ReplacePatternComponent;
use crate::ocd::options::Verbosity;
use std::path::Path;

fn test_pattern(
    index: usize,
    filename: &str,
    match_pattern_str: &str,
    replace_pattern_str: &str,
    expected: &str,
) {
    let match_pattern = super::process_match(match_pattern_str);
    let replace_pattern = super::process_replace(replace_pattern_str).unwrap();
    let result = super::apply(
        Verbosity::Debug,
        index,
        Path::new(filename),
        filename,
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

/*
case | rng          | start | end | padding | meaning
1    | {rng}        |    no |  no |      no | random number between 1 and 100
2    | {rng,5}      |    no |  no |     yes | random number between 1 and 100 padded 5 spaces
3    | {rng20}      |    no | yes |      no | random number between 1 and 20
4    | {rng20,5}    |    no | yes |     yes | random number between 1 and 20 padded 5 spaces
5    | {rng-20}     |   yes |  no |      no | invalid
6    | {rng-20,5}   |   yes |  no |     yes | invalid
7    | {rng10-20}   |   yes | yes |      no | random number between 10 and 20
8    | {rng10-20,5} |   yes | yes |     yes | random number between 10 and 20 padded 5 spaces

case | sng         | start | step | padding |
1    | {sng}       |    no |   no |      no |
2    | {sng,5}     |    no |   no |     yes |
3    | {sng+2}     |    no |  yes |      no |
4    | {sng+2,5}   |    no |  yes |     yes |
5    | {sng10}     |   yes |   no |      no |
6    | {sng10,5}   |   yes |   no |     yes |
7    | {sng10+2}   |   yes |  yes |      no |
8    | {sng10+2,5} |   yes |  yes |     yes |
*/

fn lex(input: &str) -> Vec<replace_pattern_tokens::Token> {
    let lexer = replace_pattern_lexer::Lexer::new(input);
    lexer.map(|r| r.unwrap()).map(|(_x, y, _z)| y).collect()
}

fn parse(input: &str) -> Vec<ReplacePatternComponent> {
    try_parse(input).unwrap()
}

type ParseError = lalrpop_util::ParseError<usize, Token, replace_pattern_tokens::LexicalError>;

fn try_parse(input: &str) -> Result<Vec<ReplacePatternComponent>, ParseError> {
    let lexer = replace_pattern_lexer::Lexer::new(input);
    let parser = replace_pattern_parser::ReplacePatternParser::new();
    parser.parse(lexer)
}

/// Whether the parser stopped at the dash: a range needs a start before it.
fn rejects_the_dash(input: &str) -> bool {
    matches!(
        try_parse(input),
        Err(ParseError::UnrecognizedToken {
            token: (_, Token::Dash, _),
            ..
        })
    )
}

#[test]
fn parser_test() {
    // let input = "str    123 {1} {rng10-20,5} {sng}";
    // let input = "{ str1,str2 + } {sng}";
    let input = "{sng10+2,5}";
    let program = parse(input);
    dbg!(&program);
}

#[test]
fn lexer_test() {
    let input = "str 123 {a} {A}       {rng} {rng10} {rng10+5}";
    // let input = "{123"; // fails with InvalidToken
    let tokens = lex(input);
    dbg!(tokens);
}

#[test]
fn florb0() {
    let input = "{wtf}";
    let expected = vec![Token::OpeningBrace, Token::Text(String::from("wtf}"))];
    let result = lex(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn florb1() {
    let input = "{1}";
    let expected = vec![Token::Florb(1)];
    let result = lex(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn florb2() {
    let input = "str1 {1} {2} str2";
    let expected = vec![
        Token::Text(String::from("str")),
        Token::Integer(1),
        Token::Whitespace(String::from(" ")),
        Token::Florb(1),
        Token::Whitespace(String::from(" ")),
        Token::Florb(2),
        Token::Whitespace(String::from(" ")),
        Token::Text(String::from("str")),
        Token::Integer(2),
    ];
    let result = lex(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn rng_case1_lex() {
    let input = "{rng}";
    let expected = vec![Token::RandomNumberGenerator, Token::ClosingBrace];
    let result = lex(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn rng_case1_parse() {
    let input = "{rng}";
    let expected = vec![ReplacePatternComponent::RandomNumberGenerator {
        start: 1,
        end: 100,
        padding: 0,
    }];
    let result = parse(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn rng_case2_lex() {
    let input = "{rng,5}";
    let expected = vec![
        Token::RandomNumberGenerator,
        Token::Comma,
        Token::Integer(5),
        Token::ClosingBrace,
    ];
    let result = lex(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn rng_case2_parse() {
    let input = "{rng,5}";
    let expected = vec![ReplacePatternComponent::RandomNumberGenerator {
        start: 1,
        end: 100,
        padding: 5,
    }];
    let result = parse(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn rng_case3_lex() {
    let input = "{rng10}";
    let expected = vec![
        Token::RandomNumberGenerator,
        Token::Integer(10),
        Token::ClosingBrace,
    ];
    let result = lex(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn rng_case3_parse() {
    let input = "{rng10}";
    let expected = vec![ReplacePatternComponent::RandomNumberGenerator {
        start: 1,
        end: 10,
        padding: 0,
    }];
    let result = parse(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn rng_case4_lex() {
    let input = "{rng20,5}";
    let expected = vec![
        Token::RandomNumberGenerator,
        Token::Integer(20),
        Token::Comma,
        Token::Integer(5),
        Token::ClosingBrace,
    ];
    let result = lex(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn rng_case4_parse() {
    let input = "{rng20,5}";
    let expected = vec![ReplacePatternComponent::RandomNumberGenerator {
        start: 1,
        end: 20,
        padding: 5,
    }];
    let result = parse(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn rng_case5_lex() {
    let input = "{rng-10}";
    let expected = vec![
        Token::RandomNumberGenerator,
        Token::Dash,
        Token::Integer(10),
        Token::ClosingBrace,
    ];
    let result = lex(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn rng_case5_parse() {
    assert!(rejects_the_dash("{rng-10}"));
}

#[test]
fn rng_case6_lex() {
    let input = "{rng-10,5}";
    let expected = vec![
        Token::RandomNumberGenerator,
        Token::Dash,
        Token::Integer(10),
        Token::Comma,
        Token::Integer(5),
        Token::ClosingBrace,
    ];
    let result = lex(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn rng_case6_parse() {
    assert!(rejects_the_dash("{rng-10,5}"));
}

#[test]
fn rng_case7_lex() {
    let input = "{rng10-20}";
    let expected = vec![
        Token::RandomNumberGenerator,
        Token::Integer(10),
        Token::Dash,
        Token::Integer(20),
        Token::ClosingBrace,
    ];
    let result = lex(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn rng_case7_parse() {
    let input = "{rng10-20}";
    let expected = vec![ReplacePatternComponent::RandomNumberGenerator {
        start: 10,
        end: 20,
        padding: 0,
    }];
    let result = parse(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn rng_case8_lex() {
    let input = "{rng10-20,5}";
    let expected = vec![
        Token::RandomNumberGenerator,
        Token::Integer(10),
        Token::Dash,
        Token::Integer(20),
        Token::Comma,
        Token::Integer(5),
        Token::ClosingBrace,
    ];
    let result = lex(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn rng_case8_parse() {
    let input = "{rng10-20,5}";
    let expected = vec![ReplacePatternComponent::RandomNumberGenerator {
        start: 10,
        end: 20,
        padding: 5,
    }];
    let result = parse(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn sng_case1_lex() {
    let input = "{sng}";
    let expected = vec![Token::SequentialNumberGenerator, Token::ClosingBrace];
    let result = lex(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn sng_case1_parse() {
    let input = "{sng}";
    let expected = vec![ReplacePatternComponent::SequentialNumberGenerator {
        start: 1,
        step: 1,
        padding: 0,
    }];
    let result = parse(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn sng_case2_lex() {
    let input = "{sng,5}";
    let expected = vec![
        Token::SequentialNumberGenerator,
        Token::Comma,
        Token::Integer(5),
        Token::ClosingBrace,
    ];
    let result = lex(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn sng_case2_parse() {
    let input = "{sng,5}";
    let expected = vec![ReplacePatternComponent::SequentialNumberGenerator {
        start: 1,
        step: 1,
        padding: 5,
    }];
    let result = parse(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn sng_case3_lex() {
    let input = "{sng+2}";
    let expected = vec![
        Token::SequentialNumberGenerator,
        Token::Plus,
        Token::Integer(2),
        Token::ClosingBrace,
    ];
    let result = lex(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn sng_case3_parse() {
    let input = "{sng+2}";
    let expected = vec![ReplacePatternComponent::SequentialNumberGenerator {
        start: 1,
        step: 2,
        padding: 0,
    }];
    let result = parse(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn sng_case4_lex() {
    let input = "{sng+2,5}";
    let expected = vec![
        Token::SequentialNumberGenerator,
        Token::Plus,
        Token::Integer(2),
        Token::Comma,
        Token::Integer(5),
        Token::ClosingBrace,
    ];
    let result = lex(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn sng_case4_parse() {
    let input = "{sng+2,5}";
    let expected = vec![ReplacePatternComponent::SequentialNumberGenerator {
        start: 1,
        step: 2,
        padding: 5,
    }];
    let result = parse(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn sng_case5_lex() {
    let input = "{sng10}";
    let expected = vec![
        Token::SequentialNumberGenerator,
        Token::Integer(10),
        Token::ClosingBrace,
    ];
    let result = lex(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn sng_case5_parse() {
    let input = "{sng10}";
    let expected = vec![ReplacePatternComponent::SequentialNumberGenerator {
        start: 10,
        step: 1,
        padding: 0,
    }];
    let result = parse(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn sng_case6_lex() {
    let input = "{sng10,5}";
    let expected = vec![
        Token::SequentialNumberGenerator,
        Token::Integer(10),
        Token::Comma,
        Token::Integer(5),
        Token::ClosingBrace,
    ];
    let result = lex(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn sng_case6_parse() {
    let input = "{sng10,5}";
    let expected = vec![ReplacePatternComponent::SequentialNumberGenerator {
        start: 10,
        step: 1,
        padding: 5,
    }];
    let result = parse(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn sng_case7_lex() {
    let input = "{sng10+2}";
    let expected = vec![
        Token::SequentialNumberGenerator,
        Token::Integer(10),
        Token::Plus,
        Token::Integer(2),
        Token::ClosingBrace,
    ];
    let result = lex(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn sng_case7_parse() {
    let input = "{sng10+2}";
    let expected = vec![ReplacePatternComponent::SequentialNumberGenerator {
        start: 10,
        step: 2,
        padding: 0,
    }];
    let result = parse(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn sng_case8_lex() {
    let input = "{sng10+2,5}";
    let expected = vec![
        Token::SequentialNumberGenerator,
        Token::Integer(10),
        Token::Plus,
        Token::Integer(2),
        Token::Comma,
        Token::Integer(5),
        Token::ClosingBrace,
    ];
    let result = lex(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn sng_case8_parse() {
    let input = "{sng10+2,5}";
    let expected = vec![ReplacePatternComponent::SequentialNumberGenerator {
        start: 10,
        step: 2,
        padding: 5,
    }];
    let result = parse(input);
    assert_eq!(expected.as_slice(), result.as_slice());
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

#[test]
fn invalid_match_pattern_is_an_error() {
    let error = super::extract_florb_matches("name", "^a{2,1}$").unwrap_err();
    assert!(error.to_string().contains("invalid match pattern"));
}
