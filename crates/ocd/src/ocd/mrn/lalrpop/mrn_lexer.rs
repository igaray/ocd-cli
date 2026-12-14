//! Adapts the Logos token stream of the `mrn` instruction language to the
//! spanned iterator LALRPOP expects.

use crate::ocd::mrn::lalrpop::mrn_tokens::{LexicalError, Token};
use logos::{Logos, SpannedIter};

pub type Spanned<Tok, Loc, Error> = Result<(Loc, Tok, Loc), Error>;

pub struct Lexer<'input> {
    // instead of an iterator over characters, we have a token iterator
    token_stream: SpannedIter<'input, Token>,
}

impl<'input> Lexer<'input> {
    pub fn new(input: &'input str) -> Self {
        // the Token::lexer() method is provided by the Logos trait
        Self {
            token_stream: Token::lexer(input).spanned(),
        }
    }
}

impl Iterator for Lexer<'_> {
    type Item = Spanned<Token, usize, LexicalError>;

    fn next(&mut self) -> Option<Self::Item> {
        self.token_stream.next().map(|(token, span)| match token {
            Ok(token) => Ok((span.start, token, span.end)),
            // Logos does not say where the error is: add the span.
            Err(LexicalError::InvalidInteger(_)) => Err(LexicalError::NumberTooLarge { span }),
            Err(_) => Err(LexicalError::Unreadable { span }),
        })
    }
}
