//! Token and span tests specific to this lexer.
use super::*;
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
    assert_eq!(lexed("rsu"), [unknown("rsu")]);
    assert_eq!(
        lexed("cl end r s u"),
        [
            Ok(Token::CaseLower),
            Ok(Token::End),
            Ok(Token::Replace),
            Ok(Token::Sanitize),
            Ok(Token::Underscore),
        ]
    );
    assert_eq!(lexed("i0"), [Ok(Token::Insert), Ok(Token::Index(0))]);
}
