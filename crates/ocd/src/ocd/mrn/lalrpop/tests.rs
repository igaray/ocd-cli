//! Tests for parsing the `mrn` instruction language.

use super::*;
use crate::ocd;
use crate::ocd::mrn::pattern_match::match_pattern::MatchPattern;
use crate::ocd::mrn::program::Instruction;
use crate::ocd::mrn::program::Position;
use crate::ocd::mrn::program::ReplaceArg;
use crate::ocd::mrn::program::ReplacePattern;
use crate::ocd::mrn::program::ReplacePatternComponent;

fn parse_input(input: &str) -> Vec<Instruction> {
    let lexer = ocd::mrn::lalrpop::mrn_lexer::Lexer::new(input);
    let parser = ocd::mrn::lalrpop::mrn_parser::ProgramParser::new();
    parser.parse(lexer).unwrap()
}

#[test]
fn mrn_lexer_test() {
    let input = "i 0 'str1 str2'";
    let lexer = mrn_lexer::Lexer::new(input);
    let result: Vec<Result<(usize, mrn_tokens::Token, usize), mrn_tokens::LexicalError>> =
        lexer.collect();
    let expected = vec![
        Ok((0, mrn_tokens::Token::Insert, 1)),
        Ok((2, mrn_tokens::Token::Index(0), 3)),
        Ok((
            4,
            mrn_tokens::Token::StringValue(String::from("str1 str2")),
            15,
        )),
    ];
    assert_eq!(expected, result);
}

/// What the lexer gives for `input`: each token, or the error in its place.
fn lexed(input: &str) -> Vec<Result<mrn_tokens::Token, mrn_tokens::LexicalError>> {
    mrn_lexer::Lexer::new(input)
        .map(|item| item.map(|(_, token, _)| token))
        .collect()
}

/// Logos reports an error without its place. The lexer adds the span.
#[test]
fn lexer_errors_carry_their_span() {
    use mrn_tokens::LexicalError::NumberTooLarge;
    use mrn_tokens::LexicalError::Unreadable;
    use mrn_tokens::Token;
    assert_eq!(
        lexed("cl;cu"),
        [
            Ok(Token::CaseLower),
            Err(Unreadable { span: 2..3 }),
            Ok(Token::CaseUpper)
        ]
    );
    assert_eq!(
        lexed("i 99999999999999999999999"),
        [Ok(Token::Insert), Err(NumberTooLarge { span: 2..25 })]
    );
    assert_eq!(
        lexed("-1"),
        [Err(Unreadable { span: 0..1 }), Ok(Token::Index(1))]
    );
    assert_eq!(lexed("ñ"), [Err(Unreadable { span: 0..2 })]);
    assert_eq!(lexed("'open"), [Err(Unreadable { span: 0..5 })]);
}

/// A word that is no instruction is a token, so that the parser can say what
/// it expected in its place. An instruction name is still itself.
#[test]
fn unknown_words_are_tokens() {
    use mrn_tokens::Token;
    let unknown = |word: &str| Ok(Token::Unknown(word.to_string()));
    assert_eq!(lexed("text"), [unknown("text")]);
    assert_eq!(lexed("CL"), [unknown("CL")]);
    assert_eq!(lexed("clcu"), [unknown("clcu")]);
    assert_eq!(lexed("ends"), [unknown("ends")]);
    assert_eq!(
        lexed("cl end rsu"),
        [
            Ok(Token::CaseLower),
            Ok(Token::End),
            Ok(Token::ReplaceSpaceUnderscore)
        ]
    );
    assert_eq!(lexed("i0"), [Ok(Token::Insert), Ok(Token::Index(0))]);
}

#[test]
fn parse_empty() {
    let input = "";
    let expected: Vec<Instruction> = vec![];
    let result = parse_input(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn parse_simple_instructions() {
    let input =
        "s,cl,cu,ct,cs,jc,js,jk,sc,ss,sk,rdp,rds,rdu,rpd,rps,rpu,rsd,rsp,rsu,rud,rup,rus,er,o";
    let expected: Vec<Instruction> = vec![
        Instruction::Sanitize,
        Instruction::CaseLower,
        Instruction::CaseUpper,
        Instruction::CaseTitle,
        Instruction::CaseSentence,
        Instruction::JoinCamel,
        Instruction::JoinSnake,
        Instruction::JoinKebab,
        Instruction::SplitCamel,
        Instruction::SplitSnake,
        Instruction::SplitKebab,
        Instruction::Replace {
            pattern: ReplaceArg::Dash,
            replace: ReplaceArg::Period,
        },
        Instruction::Replace {
            pattern: ReplaceArg::Dash,
            replace: ReplaceArg::Space,
        },
        Instruction::Replace {
            pattern: ReplaceArg::Dash,
            replace: ReplaceArg::Underscore,
        },
        Instruction::Replace {
            pattern: ReplaceArg::Period,
            replace: ReplaceArg::Dash,
        },
        Instruction::Replace {
            pattern: ReplaceArg::Period,
            replace: ReplaceArg::Space,
        },
        Instruction::Replace {
            pattern: ReplaceArg::Period,
            replace: ReplaceArg::Underscore,
        },
        Instruction::Replace {
            pattern: ReplaceArg::Space,
            replace: ReplaceArg::Dash,
        },
        Instruction::Replace {
            pattern: ReplaceArg::Space,
            replace: ReplaceArg::Period,
        },
        Instruction::Replace {
            pattern: ReplaceArg::Space,
            replace: ReplaceArg::Underscore,
        },
        Instruction::Replace {
            pattern: ReplaceArg::Underscore,
            replace: ReplaceArg::Dash,
        },
        Instruction::Replace {
            pattern: ReplaceArg::Underscore,
            replace: ReplaceArg::Period,
        },
        Instruction::Replace {
            pattern: ReplaceArg::Underscore,
            replace: ReplaceArg::Space,
        },
        Instruction::ExtensionRemove,
        Instruction::Reorder,
    ];
    let result = parse_input(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn parse_replace() {
    let input = "r 'str1' 'str2'";
    let expected: Vec<Instruction> = vec![Instruction::Replace {
        pattern: ReplaceArg::Text(String::from("str1")),
        replace: ReplaceArg::Text(String::from("str2")),
    }];
    let result = parse_input(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn parse_insert_beginning() {
    let input = "i 0 'str'";
    let expected: Vec<Instruction> = vec![Instruction::Insert {
        position: Position::Index(0),
        text: String::from("str"),
    }];
    let result = parse_input(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn parse_insert_middle() {
    let input = "i 3 'str'";
    let expected: Vec<Instruction> = vec![Instruction::Insert {
        position: Position::Index(3),
        text: String::from("str"),
    }];
    let result = parse_input(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn parse_insert_end() {
    let input = "i end 'str'";
    let expected: Vec<Instruction> = vec![Instruction::Insert {
        position: Position::End,
        text: String::from("str"),
    }];
    let result = parse_input(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn parse_delete_middle() {
    let input = "d 0 1";
    let expected: Vec<Instruction> = vec![Instruction::Delete {
        from: 0,
        to: Position::Index(1),
    }];
    let result = parse_input(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn parse_delete_empty_range() {
    let expected = [Instruction::Delete {
        from: 3,
        to: Position::Index(3),
    }];
    assert_eq!(parse_input("d 3 3").as_slice(), expected);
}

#[test]
fn parse_delete_end() {
    let input = "d 0 end";
    let expected: Vec<Instruction> = vec![Instruction::Delete {
        from: 0,
        to: Position::End,
    }];
    let result = parse_input(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn parse_extension_add() {
    let input = "em 'mp3'";
    let expected: Vec<Instruction> = vec![Instruction::ExtensionModify(String::from("mp3"))];
    let result = parse_input(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}

#[test]
fn parse_pattern_match() {
    let input = "p '{N} - {X}' '{1} {sng10+2,2} {2}'";
    let expected: Vec<Instruction> = vec![Instruction::PatternMatch {
        match_pattern: MatchPattern::parse("{N} - {X}").unwrap(),
        replace_pattern: ReplacePattern {
            components: vec![
                ReplacePatternComponent::Florb(1),
                ReplacePatternComponent::Literal(String::from(" ")),
                ReplacePatternComponent::SequentialNumberGenerator {
                    start: 10,
                    step: 2,
                    padding: 2,
                },
                ReplacePatternComponent::Literal(String::from(" ")),
                ReplacePatternComponent::Florb(2),
            ],
        },
    }];
    let result = parse_input(input);
    assert_eq!(expected.as_slice(), result.as_slice());
}
