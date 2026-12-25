//! The parsed form of an `mrn` rule string: a [`Program`] is a list of
//! [`Instruction`]s, applied in order to each file name.

use crate::ocd::mrn::pattern_match::match_pattern::MatchPattern;
use std::fmt::Debug;

#[derive(Debug)]
pub struct Program(Vec<Instruction>);

impl Program {
    pub const fn new(instructions: Vec<Instruction>) -> Self {
        Self(instructions)
    }

    pub const fn instructions(&self) -> &Vec<Instruction> {
        &self.0
    }
}

#[derive(Debug, PartialEq, Eq, strum_macros::Display)]
pub enum Instruction {
    Sanitize,
    CaseLower,
    CaseUpper,
    CaseTitle,
    CaseSentence,
    JoinCamel,
    JoinSnake,
    JoinKebab,
    SplitCamel,
    SplitSnake,
    SplitKebab,
    Replace {
        pattern: ReplaceArg,
        replace: ReplaceArg,
    },
    Insert {
        position: Position,
        text: String,
    },
    Delete {
        from: usize,
        to: Position,
    },
    PatternMatch {
        match_pattern: MatchPattern,
        replace_pattern: ReplacePattern,
    },
    ExtensionModify(String),
    ExtensionRemove,
    Reorder,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReplaceArg {
    Separator(Separator),
    Text(String),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Separator {
    Dash,
    Space,
    Period,
    Underscore,
}

impl Separator {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dash => "-",
            Self::Space => " ",
            Self::Period => ".",
            Self::Underscore => "_",
        }
    }
}

impl ReplaceArg {
    pub const fn as_str(&self) -> &str {
        match self {
            Self::Separator(separator) => separator.as_str(),
            Self::Text(text) => text.as_str(),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Position {
    End,
    Index(usize),
}

#[derive(Debug, PartialEq, Eq)]
pub struct ReplacePattern {
    pub components: Vec<ReplacePatternComponent>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReplacePatternComponent {
    Literal(String),
    Florb(usize),
    ShaGenerator,
    RandomNumberGenerator {
        start: usize,
        end: usize,
        padding: usize,
    },
    SequentialNumberGenerator {
        start: usize,
        step: usize,
        padding: usize,
    },
}
