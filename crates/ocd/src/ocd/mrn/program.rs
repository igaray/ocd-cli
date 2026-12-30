//! The parsed form of an `mrn` rule string: a [`Program`] is a list of
//! [`Instruction`]s, applied in order to each file name.

use crate::ocd::mrn::pattern_match::match_pattern::MatchPattern;
use std::fmt::Debug;

#[derive(Debug)]
pub struct Program {
    instructions: Vec<Instruction>,
    pub(super) spans: Vec<std::ops::Range<usize>>,
    pub(super) instruction_width: usize,
}

impl Program {
    pub const fn new(instructions: Vec<Instruction>) -> Self {
        Self {
            instructions,
            spans: Vec::new(),
            instruction_width: 0,
        }
    }

    pub(super) fn parsed(
        text: &str,
        operations: Vec<(Instruction, std::ops::Range<usize>)>,
    ) -> Self {
        let (instructions, spans): (_, Vec<_>) = operations.into_iter().unzip();
        let instruction_width = spans
            .iter()
            .filter_map(|span| text.get(span.clone()))
            .map(unicode_width::UnicodeWidthStr::width)
            .max()
            .unwrap_or_default();
        Self {
            instructions,
            spans,
            instruction_width,
        }
    }

    pub const fn instructions(&self) -> &Vec<Instruction> {
        &self.instructions
    }
}

#[derive(Debug, PartialEq, Eq, strum_macros::Display)]
pub enum Instruction {
    Style(super::style::Style),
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
    DateSort(Vec<crate::ocd::date::DateSource>),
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
