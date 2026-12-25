//! Language contract: use the same entry point as the CLI, never backend tokens or parsers.
use super::parse_program;
use crate::ocd::mrn::pattern_match::match_pattern::MatchPattern;
use crate::ocd::mrn::program::Instruction;
use crate::ocd::mrn::program::Position;
use crate::ocd::mrn::program::ReplaceArg;
use crate::ocd::mrn::program::ReplacePattern;
use crate::ocd::mrn::program::ReplacePatternComponent;

fn assert_instructions(rules: &str, expected: &[Instruction]) {
    let program = parse_program(rules).unwrap();
    assert_eq!(program.instructions().as_slice(), expected, "{rules}");
}

#[test]
fn replace_operands() {
    assert_instructions(
        "r 'd' s,r u '',r p p",
        &[
            Instruction::Replace {
                pattern: ReplaceArg::Text("d".into()),
                replace: ReplaceArg::Space,
            },
            Instruction::Replace {
                pattern: ReplaceArg::Underscore,
                replace: ReplaceArg::Text(String::new()),
            },
            Instruction::Replace {
                pattern: ReplaceArg::Period,
                replace: ReplaceArg::Period,
            },
        ],
    );
    for rules in ["rdp", "r dp", "r d", "r s x", "r n p", "r d p s"] {
        assert!(parse_program(rules).is_err(), "{rules}");
    }
}

#[test]
fn parse_empty() {
    let input = "";
    let expected: Vec<Instruction> = vec![];
    assert_instructions(input, &expected);
}

#[test]
fn parse_simple_instructions() {
    let input = "s,cl,cu,ct,cs,jc,js,jk,sc,ss,sk,r d p,r d s,r d u,r p d,r p s,r p u,r s d,r s p,r s u,r u d,r u p,r u s,er,o";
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
    assert_instructions(input, &expected);
}

#[test]
fn parse_replace() {
    let input = "r 'str1' 'str2'";
    let expected: Vec<Instruction> = vec![Instruction::Replace {
        pattern: ReplaceArg::Text(String::from("str1")),
        replace: ReplaceArg::Text(String::from("str2")),
    }];
    assert_instructions(input, &expected);
}

#[test]
fn parse_insert_beginning() {
    let input = "i 0 'str'";
    let expected: Vec<Instruction> = vec![Instruction::Insert {
        position: Position::Index(0),
        text: String::from("str"),
    }];
    assert_instructions(input, &expected);
}

#[test]
fn parse_insert_middle() {
    let input = "i 3 'str'";
    let expected: Vec<Instruction> = vec![Instruction::Insert {
        position: Position::Index(3),
        text: String::from("str"),
    }];
    assert_instructions(input, &expected);
}

#[test]
fn parse_insert_end() {
    let input = "i end 'str'";
    let expected: Vec<Instruction> = vec![Instruction::Insert {
        position: Position::End,
        text: String::from("str"),
    }];
    assert_instructions(input, &expected);
}

#[test]
fn parse_delete_middle() {
    let input = "d 0 1";
    let expected: Vec<Instruction> = vec![Instruction::Delete {
        from: 0,
        to: Position::Index(1),
    }];
    assert_instructions(input, &expected);
}

#[test]
fn parse_delete_empty_range() {
    let expected = [Instruction::Delete {
        from: 3,
        to: Position::Index(3),
    }];
    assert_instructions("d 3 3", &expected);
}

#[test]
fn parse_delete_end() {
    let input = "d 0 end";
    let expected: Vec<Instruction> = vec![Instruction::Delete {
        from: 0,
        to: Position::End,
    }];
    assert_instructions(input, &expected);
}

#[test]
fn parse_extension_modify() {
    let input = "em 'mp3'";
    let expected: Vec<Instruction> = vec![Instruction::ExtensionModify(String::from("mp3"))];
    assert_instructions(input, &expected);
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
    assert_instructions(input, &expected);
}
