//! Tests of what each kind of invalid rule string is reported as. These are
//! the failure tests of the lexer and the parser.

use crate::ocd::mrn::parse_program;

/// The message, the text of the rules that the report points at, the label,
/// and the help.
type Reported<'a> = (&'a str, &'a str, &'a str, Option<&'a str>);

/// Checks that each rule string is refused with the given report.
fn check(cases: &[(&str, Reported)]) {
    for (rules, (message, text, label, help)) in cases {
        let diagnostic = parse_program(rules).unwrap_err();
        assert_eq!(diagnostic.message, *message, "message for `{rules}`");
        assert_eq!(
            rules.get(diagnostic.span.clone()),
            Some(*text),
            "span for `{rules}`"
        );
        assert_eq!(diagnostic.label, *label, "label for `{rules}`");
        assert_eq!(diagnostic.help.as_deref(), *help, "help for `{rules}`");
    }
}

const QUOTE_HELP: Option<&str> = Some("text is written in single quotes: 'text'");
const NOT_A_RULE: &str = "not part of a rule";
const INSTRUCTION: &str = "expected an instruction";
const TEXT: &str = "expected text in single quotes";
const COMMA: &str = "expected a comma";
const EARLY: &str = "the rules end too early";

#[test]
fn text_that_is_no_token() {
    check(&[
        ("er;em", ("cannot read `;`", ";", NOT_A_RULE, None)),
        ("i -1 'x'", ("cannot read `-`", "-", NOT_A_RULE, None)),
        ("@", ("cannot read `@`", "@", NOT_A_RULE, None)),
        ("er,ñ", ("cannot read `ñ`", "ñ", NOT_A_RULE, None)),
        ("em .txt", ("cannot read `.`", ".", NOT_A_RULE, None)),
    ]);
}

#[test]
fn a_quote_that_is_not_closed() {
    let unclosed = (
        "text has no closing quote",
        "'",
        "the text starts here",
        QUOTE_HELP,
    );
    check(&[
        ("i 0 'unclosed", unclosed),
        ("r 'a' '", unclosed),
        ("'", unclosed),
        ("p '{X}' 'a", unclosed),
    ]);
    let diagnostic = parse_program("r 'a' 'b").unwrap_err();
    assert_eq!(diagnostic.span, 6..7, "the quote that opens `'b`");
}

#[test]
fn a_number_that_does_not_fit() {
    let digits = "9".repeat(30);
    for rules in [format!("i {digits} 'x'"), format!("d 0 {digits}")] {
        let diagnostic = parse_program(&rules).unwrap_err();
        assert_eq!(diagnostic.message, "the number is too large");
        assert_eq!(rules.get(diagnostic.span), Some(digits.as_str()));
        assert_eq!(diagnostic.label, "does not fit");
    }
}

/// A word that is no instruction reaches the parser, which says what it
/// expected in its place.
#[test]
fn a_word_that_is_no_instruction() {
    check(&[
        (
            "zz",
            (
                "expected an instruction, found `zz`",
                "zz",
                INSTRUCTION,
                None,
            ),
        ),
        (
            "CL",
            (
                "expected an instruction, found `CL`",
                "CL",
                INSTRUCTION,
                None,
            ),
        ),
        (
            "er,clcu",
            (
                "expected an instruction, found `clcu`",
                "clcu",
                INSTRUCTION,
                None,
            ),
        ),
        (
            "rename",
            (
                "expected an instruction, found `rename`",
                "rename",
                INSTRUCTION,
                None,
            ),
        ),
    ]);
}

/// `ea` was the name of `em`. It is a word like any other now.
#[test]
fn the_old_name_of_em_is_not_an_instruction() {
    check(&[(
        "ea 'txt'",
        (
            "expected an instruction, found `ea`",
            "ea",
            INSTRUCTION,
            None,
        ),
    )]);
    assert!(parse_program("em 'txt'").is_ok());
}

/// Issue #19: `i text 0` used to be `InvalidToken`.
#[test]
fn a_word_where_an_argument_belongs() {
    check(&[
        (
            "i text 0",
            (
                "expected a number or `end`, found `text`",
                "text",
                "expected a number or `end`",
                None,
            ),
        ),
        (
            "i 0 text",
            (
                "expected text in single quotes, found `text`",
                "text",
                TEXT,
                Some("text is written in single quotes: 'text'"),
            ),
        ),
        (
            "em txt",
            (
                "expected text in single quotes, found `txt`",
                "txt",
                TEXT,
                Some("text is written in single quotes: 'txt'"),
            ),
        ),
        (
            "d x 2",
            (
                "expected a number, found `x`",
                "x",
                "expected a number",
                None,
            ),
        ),
    ]);
}

#[test]
fn arguments_in_the_wrong_order() {
    check(&[
        (
            "i 'text' 0",
            (
                "expected a number or `end`, found `'text'`",
                "'text'",
                "expected a number or `end`",
                None,
            ),
        ),
        (
            "d end 2",
            (
                "expected a number, found `end`",
                "end",
                "expected a number",
                None,
            ),
        ),
        (
            "r 1 'a'",
            (
                "expected text in single quotes or a separator (`d`, `p`, `s`, `u`), found `1`",
                "1",
                "expected text in single quotes or a separator (`d`, `p`, `s`, `u`)",
                None,
            ),
        ),
        (
            "p 1 'a'",
            ("expected text in single quotes, found `1`", "1", TEXT, None),
        ),
    ]);
}

#[test]
fn missing_arguments() {
    let text_here = "expected text in single quotes here";
    check(&[
        ("i", (EARLY, "", "expected a number or `end` here", None)),
        ("i 0", (EARLY, "", text_here, None)),
        ("d", (EARLY, "", "expected a number here", None)),
        ("d 0", (EARLY, "", "expected a number or `end` here", None)),
        (
            "r 'a'",
            (
                EARLY,
                "",
                "expected text in single quotes or a separator (`d`, `p`, `s`, `u`) here",
                None,
            ),
        ),
        ("p '{X}'", (EARLY, "", text_here, None)),
        ("em", (EARLY, "", text_here, None)),
        (
            "i 0,er",
            ("expected text in single quotes, found `,`", ",", TEXT, None),
        ),
    ]);
    assert_eq!(parse_program("er,i 0").unwrap_err().span, 6..6);
}

#[test]
fn style_diagnostics_distinguish_case_and_separator() {
    check(&[
        (
            "s d",
            (
                "expected a case (`l`, `u`, `i`, `t`, `s`, `c`) or a comma, found `d`",
                "d",
                "expected a case (`l`, `u`, `i`, `t`, `s`, `c`) or a comma",
                None,
            ),
        ),
        (
            "s c x",
            (
                "expected a separator (`n`, `s`, `p`, `u`, `d`) or a comma, found `x`",
                "x",
                "expected a separator (`n`, `s`, `p`, `u`, `d`) or a comma",
                None,
            ),
        ),
    ]);
}

#[test]
fn trailing_junk() {
    check(&[
        ("er em", ("expected a comma, found `em`", "em", COMMA, None)),
        ("er 3", ("expected a comma, found `3`", "3", COMMA, None)),
        (
            "i 0 'a' 'b'",
            ("expected a comma, found `'b'`", "'b'", COMMA, None),
        ),
        (
            "er end",
            ("expected a comma, found `end`", "end", COMMA, None),
        ),
        ("d 0 2 4", ("expected a comma, found `4`", "4", COMMA, None)),
    ]);
}

#[test]
fn malformed_comma_lists() {
    check(&[
        (
            "er,,em",
            ("expected an instruction, found `,`", ",", INSTRUCTION, None),
        ),
        (
            ",er",
            ("expected an instruction, found `,`", ",", INSTRUCTION, None),
        ),
        (
            "er,3",
            ("expected an instruction, found `3`", "3", INSTRUCTION, None),
        ),
        (
            "'a'",
            (
                "expected an instruction, found `'a'`",
                "'a'",
                INSTRUCTION,
                None,
            ),
        ),
    ]);
    assert_eq!(parse_program("er,,em").unwrap_err().span, 3..4);
}

/// The grammar allows these, and they are not errors.
#[test]
fn an_empty_program_and_a_trailing_comma_are_accepted() {
    for rules in ["", " ", "er,", "er , s l ,", "\ter\n"] {
        assert!(parse_program(rules).is_ok(), "`{rules}`");
    }
}

#[test]
fn a_delete_range_that_starts_after_its_end() {
    let message = "the delete range starts after its end";
    let help = Some("write `d <from> <to>` with <from> at or before <to>");
    check(&[
        (
            "er,d 4 2,em",
            (message, "d 4 2", "the start 4 is after the end 2", help),
        ),
        (
            "d  10   9",
            (
                message,
                "d  10   9",
                "the start 10 is after the end 9",
                help,
            ),
        ),
    ]);
    for rules in ["d 2 2", "d 4 end", "d 0 0"] {
        assert!(parse_program(rules).is_ok(), "`{rules}`");
    }
}

#[test]
fn an_invalid_match_pattern_points_into_the_pattern() {
    let florbs = Some("the florbs are {A}, {N}, {T}, {X} and {D}");
    check(&[
        (
            "er,p 'é{Q}' 'x'",
            (
                "invalid match pattern: unknown florb `{Q}`",
                "{Q}",
                "not a florb",
                florbs,
            ),
        ),
        (
            "p 'a{2,1}' 'x'",
            (
                "invalid match pattern: unknown florb `{2,1}`",
                "{2,1}",
                "not a florb",
                florbs,
            ),
        ),
        (
            "p 'ab{N' 'x'",
            (
                "invalid match pattern: `{` has no `}`",
                "{",
                "opened here",
                Some("write `{{` for a literal `{`"),
            ),
        ),
        (
            "p 'a}b' 'x'",
            (
                "invalid match pattern: `}` has no `{`",
                "}",
                "closed here",
                Some("write `}}` for a literal `}`"),
            ),
        ),
        (
            "p '' 'x'",
            (
                "invalid match pattern: the pattern is empty",
                "''",
                "a pattern needs text",
                None,
            ),
        ),
    ]);
}

#[test]
fn an_invalid_replace_pattern_points_into_the_pattern() {
    let numbered = Some("florbs are numbered from 1");
    check(&[
        (
            "p '{A}' 'x{9}y'",
            (
                "invalid replace pattern: no florb `{9}`",
                "{9}",
                "the match pattern has 1 florb",
                numbered,
            ),
        ),
        (
            "p 'plain' '{0}'",
            (
                "invalid replace pattern: no florb `{0}`",
                "{0}",
                "the match pattern has no florbs",
                numbered,
            ),
        ),
        (
            "p '{A}' '{wtf}'",
            (
                "invalid replace pattern: cannot read `{wtf}`",
                "{wtf}",
                "not understood",
                Some("expected a florb number such as {1}, or {sha}, {sng} or {rng}"),
            ),
        ),
        (
            "p '{A}' '{1} {rng9-2}'",
            (
                "invalid replace pattern: cannot read `{rng9-2}`",
                "{rng9-2}",
                "not understood",
                Some(
                    "expected a range that starts at or below its end; \
                     without S it starts at 1",
                ),
            ),
        ),
        (
            "p '{A}' '{sng,256}'",
            (
                "invalid replace pattern: cannot read `{sng,256}`",
                "{sng,256}",
                "not understood",
                Some("expected a padding of at most 255"),
            ),
        ),
        (
            "p '{A}' 'a}'",
            (
                "invalid replace pattern: `}` has no `{`",
                "}",
                "closed here",
                Some("write `}}` for a literal `}`"),
            ),
        ),
        (
            "p '{A}' ''",
            (
                "invalid replace pattern: the pattern is empty",
                "''",
                "a pattern needs text",
                None,
            ),
        ),
    ]);
}

/// The first problem is the one reported.
#[test]
fn only_the_first_problem_is_reported() {
    let diagnostic = parse_program("zz,p '{Q}' 'x',d 4 2").unwrap_err();
    assert_eq!(diagnostic.message, "expected an instruction, found `zz`");
}

fn rendered(rules: &str) -> String {
    parse_program(rules).unwrap_err().render(rules, false)
}

#[test]
fn a_report_shows_the_rules_and_points_at_the_problem() {
    assert_eq!(
        rendered("i text 0"),
        "invalid rules: expected a number or `end`, found `text`
   ╭─[ rules:1:3 ]
   │
 1 │ i text 0
   │   ──┬─
   │     ╰─── expected a number or `end`
───╯"
    );
}

#[test]
fn a_report_ends_with_the_help() {
    assert_eq!(
        rendered("er,p 'é{Q}' 'x'"),
        "invalid rules: invalid match pattern: unknown florb `{Q}`
   ╭─[ rules:1:8 ]
   │
 1 │ er,p 'é{Q}' 'x'
   │        ─┬─
   │         ╰─── not a florb
   │
   │ Help: the florbs are {A}, {N}, {T}, {X} and {D}
───╯"
    );
}

#[test]
fn a_report_can_point_at_the_end_of_the_rules() {
    assert_eq!(
        rendered("i 0"),
        "invalid rules: the rules end too early
   ╭─[ rules:1:4 ]
   │
 1 │ i 0
   │    │
   │    ╰─ expected text in single quotes here
───╯"
    );
}

#[test]
fn colors_are_only_added_on_request() {
    let diagnostic = parse_program("zz").unwrap_err();
    assert!(!diagnostic.render("zz", false).contains('\u{1b}'));
    let colored = diagnostic.render("zz", true);
    assert!(colored.starts_with("\u{1b}["), "{colored:?}");
    assert!(colored.contains("expected an instruction, found `zz`"));
}

#[test]
fn date_sources_are_distinct_within_each_instruction() {
    for (rules, letter) in [
        ("tss f f", "f"),
        ("tss p e p", "p"),
        ("i 0 'é',tss e p f e", "e"),
    ] {
        let diagnostic = parse_program(rules).unwrap_err();
        assert_eq!(
            diagnostic.message,
            format!("duplicate date source `{letter}`")
        );
        assert_eq!(diagnostic.span, rules.rfind(letter).unwrap()..rules.len());
        assert_eq!(diagnostic.label, "already specified for this `tss`");
        assert!(diagnostic.help.is_some());
    }
}

#[test]
fn date_sort_does_not_accept_aliases_or_long_or_quoted_sources() {
    for alias in ["t", "dt", "dm", "tssp"] {
        assert!(parse_program(alias).is_err(), "{alias}");
    }
    for operand in ["exif", "ep", "'p'", "x", "1"] {
        let rules = format!("tss {operand}");
        let diagnostic = parse_program(&rules).unwrap_err();
        assert_eq!(
            diagnostic.message,
            format!("expected a date source (`p`, `e`, `f`) or a comma, found `{operand}`")
        );
        assert_eq!(rules.get(diagnostic.span), Some(operand));
    }
}
