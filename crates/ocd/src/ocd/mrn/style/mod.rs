//! Formatting modes of the MRN style instruction.
use super::program::Separator;
mod capitalization;
mod words;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capitalization {
    Lower,
    Upper,
    Invert,
    Title,
    Sentence,
    Camel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Sanitize,
    Characters(Capitalization),
    Words {
        capitalization: Capitalization,
        /// None joins the words without inserting any characters.
        separator: Option<Separator>,
    },
}
