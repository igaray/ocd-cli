//! Tokens of the `mrn` instruction language. The matching rules are the Logos
//! attributes on [`Token`].

use logos::Logos;
use std::fmt;
use std::num::ParseIntError;

#[allow(clippy::enum_variant_names)]
#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub enum LexicalError {
    InvalidInteger(ParseIntError),
    /// `d <from> <to>` with `from` after `to`.
    InvalidDeleteRange {
        from: usize,
        to: usize,
    },
    /// The match pattern of `p` cannot be read. The text says why.
    InvalidMatchPattern(String),
    /// The replace pattern of `p` cannot be read. The text says why.
    InvalidReplacePattern(String),
    #[default]
    InvalidToken,
}

impl fmt::Display for LexicalError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::InvalidMatchPattern(reason) | Self::InvalidReplacePattern(reason) => {
                write!(f, "{reason}")
            }
            Self::InvalidDeleteRange { from, to } => write!(
                f,
                "invalid range in `d {from} {to}`: the start {from} is after the end {to}"
            ),
            _ => write!(f, "{self:?}"),
        }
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
    #[token("ea")]
    ExtensionAdd,
    #[token("er")]
    ExtensionRemove,
    #[token("o")]
    Reorder,
    #[token("p")]
    PatternMatch,
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
