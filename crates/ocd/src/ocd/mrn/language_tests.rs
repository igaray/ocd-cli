//! Language contract: use the same entry point as the CLI, never backend tokens or parsers.
use super::parse_program;
use crate::ocd::mrn::pattern_match::match_pattern::MatchPattern;
use crate::ocd::mrn::program::Instruction;
use crate::ocd::mrn::program::Position;
use crate::ocd::mrn::program::ReplaceArg;
use crate::ocd::mrn::program::ReplacePattern;
use crate::ocd::mrn::program::ReplacePatternComponent;
use crate::ocd::mrn::program::Separator;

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
                replace: ReplaceArg::Separator(Separator::Space),
            },
            Instruction::Replace {
                pattern: ReplaceArg::Separator(Separator::Underscore),
                replace: ReplaceArg::Text(String::new()),
            },
            Instruction::Replace {
                pattern: ReplaceArg::Separator(Separator::Period),
                replace: ReplaceArg::Separator(Separator::Period),
            },
        ],
    );
    for rules in ["rdp", "r dp", "r d", "r s x", "r n p", "r d p s"] {
        assert!(parse_program(rules).is_err(), "{rules}");
    }
}

#[test]
fn style_arguments_are_positional() {
    use super::style::{Capitalization, Style};
    for (letter, capitalization) in [
        ("l", Capitalization::Lower),
        ("u", Capitalization::Upper),
        ("i", Capitalization::Invert),
        ("t", Capitalization::Title),
        ("s", Capitalization::Sentence),
        ("c", Capitalization::Camel),
    ] {
        assert_instructions(
            &format!("s {letter}"),
            &[Instruction::Style(Style::Characters(capitalization))],
        );
        for (suffix, separator) in [
            ("n", None),
            ("s", Some(Separator::Space)),
            ("p", Some(Separator::Period)),
            ("u", Some(Separator::Underscore)),
            ("d", Some(Separator::Dash)),
        ] {
            assert_instructions(
                &format!("s {letter} {suffix}"),
                &[Instruction::Style(Style::Words {
                    capitalization,
                    separator,
                })],
            );
        }
    }
}

#[test]
fn reject_compact_or_invalid_styles() {
    for rules in [
        "cl", "cu", "ct", "cs", "jc", "js", "jk", "sc", "ss", "sk", "sl", "s ln", "s n", "s l i",
        "s t u s",
    ] {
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
    let input = "s,r d p,r d s,r d u,r p d,r p s,r p u,r s d,r s p,r s u,r u d,r u p,r u s,er";
    let expected: Vec<Instruction> = vec![
        Instruction::Style(super::style::Style::Sanitize),
        Instruction::Replace {
            pattern: ReplaceArg::Separator(Separator::Dash),
            replace: ReplaceArg::Separator(Separator::Period),
        },
        Instruction::Replace {
            pattern: ReplaceArg::Separator(Separator::Dash),
            replace: ReplaceArg::Separator(Separator::Space),
        },
        Instruction::Replace {
            pattern: ReplaceArg::Separator(Separator::Dash),
            replace: ReplaceArg::Separator(Separator::Underscore),
        },
        Instruction::Replace {
            pattern: ReplaceArg::Separator(Separator::Period),
            replace: ReplaceArg::Separator(Separator::Dash),
        },
        Instruction::Replace {
            pattern: ReplaceArg::Separator(Separator::Period),
            replace: ReplaceArg::Separator(Separator::Space),
        },
        Instruction::Replace {
            pattern: ReplaceArg::Separator(Separator::Period),
            replace: ReplaceArg::Separator(Separator::Underscore),
        },
        Instruction::Replace {
            pattern: ReplaceArg::Separator(Separator::Space),
            replace: ReplaceArg::Separator(Separator::Dash),
        },
        Instruction::Replace {
            pattern: ReplaceArg::Separator(Separator::Space),
            replace: ReplaceArg::Separator(Separator::Period),
        },
        Instruction::Replace {
            pattern: ReplaceArg::Separator(Separator::Space),
            replace: ReplaceArg::Separator(Separator::Underscore),
        },
        Instruction::Replace {
            pattern: ReplaceArg::Separator(Separator::Underscore),
            replace: ReplaceArg::Separator(Separator::Dash),
        },
        Instruction::Replace {
            pattern: ReplaceArg::Separator(Separator::Underscore),
            replace: ReplaceArg::Separator(Separator::Period),
        },
        Instruction::Replace {
            pattern: ReplaceArg::Separator(Separator::Underscore),
            replace: ReplaceArg::Separator(Separator::Space),
        },
        Instruction::ExtensionRemove,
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

#[test]
fn date_sort_accepts_every_ordered_subset_and_resets_at_commas() {
    use crate::ocd::date::DateSource::{Exif, Filesystem, Path};
    for (rules, sources) in [
        ("tss", vec![Path, Exif, Filesystem]),
        ("tss p", vec![Path]),
        ("tss e", vec![Exif]),
        ("tss f", vec![Filesystem]),
        ("tss p e", vec![Path, Exif]),
        ("tss p f", vec![Path, Filesystem]),
        ("tss e p", vec![Exif, Path]),
        ("tss e f", vec![Exif, Filesystem]),
        ("tss f p", vec![Filesystem, Path]),
        ("tss f e", vec![Filesystem, Exif]),
        ("tss p e f", vec![Path, Exif, Filesystem]),
        ("tss p f e", vec![Path, Filesystem, Exif]),
        ("tss e p f", vec![Exif, Path, Filesystem]),
        ("tss e f p", vec![Exif, Filesystem, Path]),
        ("tss f e p", vec![Filesystem, Exif, Path]),
        ("tss f p e", vec![Filesystem, Path, Exif]),
    ] {
        assert_instructions(rules, &[Instruction::DateSort(sources)]);
    }
    assert_instructions(
        "tss p,tss e p,",
        &[
            Instruction::DateSort(vec![Path]),
            Instruction::DateSort(vec![Exif, Path]),
        ],
    );
}

#[test]
fn instruction_spans_preserve_original_spacing_and_quoted_commas() {
    let text = " s l , r  '界,' '_' ,";
    let program = super::parse_program(text).unwrap();
    assert_eq!(
        program
            .spans
            .iter()
            .map(|r| text.get(r.clone()).unwrap())
            .collect::<Vec<_>>(),
        ["s l", "r  '界,' '_'"]
    );
    assert_eq!(program.instruction_width, 12);
}
