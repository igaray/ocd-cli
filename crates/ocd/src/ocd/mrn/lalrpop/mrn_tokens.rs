//! Tokens of the `mrn` instruction language. The matching rules are the Logos
//! attributes on [`Token`].

use crate::ocd::mrn::pattern_match::braces::PatternError;
use logos::Logos;
use std::fmt;
use std::num::ParseIntError;
use std::ops::Range;

/// The side of a pattern match instruction that a pattern is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternSide {
    Match,
    Replace,
}

impl fmt::Display for PatternSide {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::Match => "match",
            Self::Replace => "replace",
        })
    }
}

/// What the lexer or a grammar action found wrong. Spans and positions are
/// byte offsets in the rule string. `mrn::diagnostics` turns these into
/// messages.
#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub enum LexicalError {
    /// Text that is no token, as Logos reports it. The lexer replaces it
    /// with [`LexicalError::Unreadable`], which has the span.
    #[default]
    InvalidToken,
    /// A number that does not fit, as Logos reports it. The lexer replaces
    /// it with [`LexicalError::NumberTooLarge`], which has the span.
    InvalidInteger(ParseIntError),
    /// Text that is no token.
    Unreadable { span: Range<usize> },
    /// A number that does not fit.
    NumberTooLarge { span: Range<usize> },
    /// `d <from> <to>` with `from` after `to`. The span is the instruction.
    DeleteRange {
        span: Range<usize>,
        from: usize,
        to: usize,
    },
    /// A pattern of `p` cannot be read. `start` is where its opening quote is.
    Pattern {
        side: PatternSide,
        start: usize,
        error: PatternError,
    },
}

impl fmt::Display for LexicalError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl From<ParseIntError> for LexicalError {
    fn from(err: ParseIntError) -> Self {
        Self::InvalidInteger(err)
    }
}

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
#[logos(skip r"[ \t\n\f]+", error = LexicalError)]
pub enum Token {
    #[regex("'[^']*'", |lex| lex.slice().trim_matches('\'').to_string())]
    StringValue(String),
    #[regex("[0-9]+", |lex| lex.slice().parse())]
    Index(usize),
    #[token("'")]
    Apostrophe,
    #[token(",")]
    Comma,
    #[token("s")]
    Sanitize,
    #[token("cl")]
    CaseLower,
    #[token("cu")]
    CaseUpper,
    #[token("ct")]
    CaseTitle,
    #[token("cs")]
    CaseSentence,
    #[token("jc")]
    JoinCamel,
    #[token("js")]
    JoinSnake,
    #[token("jk")]
    JoinKebab,
    #[token("sc")]
    SplitCamel,
    #[token("ss")]
    SplitSnake,
    #[token("sk")]
    SplitKebab,
    #[token("r")]
    Replace,
    #[token("rdp")]
    ReplaceDashPeriod,
    #[token("rds")]
    ReplaceDashSpace,
    #[token("rdu")]
    ReplaceDashUnderscore,
    #[token("rpd")]
    ReplacePeriodDash,
    #[token("rps")]
    ReplacePeriodSpace,
    #[token("rpu")]
    ReplacePeriodUnderscore,
    #[token("rsd")]
    ReplaceSpaceDash,
    #[token("rsp")]
    ReplaceSpacePeriod,
    #[token("rsu")]
    ReplaceSpaceUnderscore,
    #[token("rud")]
    ReplaceUnderscoreDash,
    #[token("rup")]
    ReplaceUnderscorePeriod,
    #[token("rus")]
    ReplaceUnderscoreSpace,
    #[token("i")]
    Insert,
    #[token("end")]
    End,
    #[token("d")]
    Delete,
    #[token("em")]
    ExtensionModify,
    #[token("er")]
    ExtensionRemove,
    #[token("o")]
    Reorder,
    #[token("p")]
    PatternMatch,
    /// A word that is no instruction. No rule of the grammar takes it, so
    /// the parser reports it together with what it expected in its place.
    #[regex("[a-zA-Z]+", |lex| lex.slice().to_string(), priority = 1)]
    Unknown(String),
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
