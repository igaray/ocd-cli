//! The file name transformations behind the `mrn` instructions. Each takes
//! the file name without its extension and returns the new one.

use crate::ocd::mrn::program::Position;
use crate::ocd::mrn::program::ReplaceArg;

/// Keeps the runs of ASCII letters and digits, joined by single spaces.
pub(super) fn apply_sanitize(filename: &str) -> String {
    filename
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|run| !run.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn apply_replace(filename: &str, pattern: &ReplaceArg, replace: &ReplaceArg) -> String {
    filename.replace(pattern.as_str(), replace.as_str())
}

/// The byte offset of the character at `position` in `text`, counting
/// characters from 0. A position at or past the end is the end of the text.
fn offset(text: &str, position: &Position) -> usize {
    match position {
        Position::End => text.len(),
        Position::Index(index) => text
            .char_indices()
            .nth(*index)
            .map_or(text.len(), |(offset, _)| offset),
    }
}

/// Inserts `text` before the character at `position`. A position past the
/// end appends.
pub(super) fn apply_insert(filename: &str, text: &str, position: &Position) -> String {
    let mut new = String::from(filename);
    new.insert_str(offset(filename, position), text);
    new
}

/// Deletes the characters from position `from` up to, not including, `to`.
/// Positions past the end are the end, so a range that starts there deletes
/// nothing. Neither does a range whose start is after its end; the parser
/// refuses those.
pub(super) fn apply_delete(filename: &str, from: usize, to: &Position) -> String {
    let from = offset(filename, &Position::Index(from));
    let to = offset(filename, to);
    let mut new = String::from(filename);
    if from < to {
        new.replace_range(from..to, "");
    }
    new
}
