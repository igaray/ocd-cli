//! The file name transformations behind the `mrn` instructions. Each takes
//! the file name without its extension and returns the new one.

use crate::ocd::mrn::program::Position;
use crate::ocd::mrn::program::ReplaceArg;
use anyhow::Result;
use anyhow::anyhow;
use heck::ToKebabCase;
use heck::ToSnakeCase;
use heck::ToTitleCase;
use heck::ToUpperCamelCase;

/// Keeps the runs of ASCII letters and digits, joined by single spaces.
pub(super) fn apply_sanitize(filename: &str) -> String {
    filename
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|run| !run.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn apply_lower_case(filename: &str) -> String {
    filename.to_lowercase()
}

pub(super) fn apply_upper_case(filename: &str) -> String {
    filename.to_uppercase()
}

pub(super) fn apply_title_case(filename: &str) -> String {
    // Original
    // let mut titlecase_words = Vec::new();
    // for word in filename.split_whitespace() {
    //     let titlecase_word = titlecase_word(word);
    //     titlecase_words.push(titlecase_word);
    // }
    // titlecase_words.join(" ")

    // An alternative is this single-line implementation:
    // voca_rs::case::title_case(filename)
    // but it doesn't have the same behavior.

    filename.to_title_case()
}

pub(super) fn apply_sentence_case(filename: &str) -> String {
    // Original
    let words: Vec<&str> = filename.split_whitespace().collect();
    if let Some((first_word, remaining_words)) = words.split_first() {
        let titlecase_word = titlecase_word(first_word);
        let mut sentencecase_words = vec![titlecase_word];
        for word in remaining_words {
            sentencecase_words.push(word.to_lowercase());
        }
        sentencecase_words.join(" ")
    } else {
        String::from(filename)
    }

    // An alternative is this single-line implementation:
    // voca_rs::case::capitalize(filename, true)
    // but it doesn't have the same behavior.
    // Split the words in the filename separated by whitespace,
    // and collect them into a vector so we can call split_first()
}

fn titlecase_word(word: &str) -> String {
    let mut titlecase_word = String::new();
    let chars: Vec<char> = word.chars().collect();
    if let Some((first_char, remaining_chars)) = chars.split_first() {
        for c in first_char.to_uppercase() {
            titlecase_word.push(c);
        }
        for c in remaining_chars {
            for d in c.to_lowercase() {
                titlecase_word.push(d);
            }
        }
    }
    titlecase_word
}

pub(super) fn apply_join_camel_case(filename: &str) -> String {
    filename.to_upper_camel_case()
}

pub(super) fn apply_join_snake_case(filename: &str) -> String {
    filename.to_snake_case()
}

pub(super) fn apply_join_kebab_case(filename: &str) -> String {
    filename.to_kebab_case()
}

pub(super) fn apply_split_camel_case(filename: &str) -> String {
    filename.to_title_case()
}

pub(super) fn apply_split_snake_case(filename: &str) -> String {
    filename.to_title_case()
}

pub(super) fn apply_split_kebab_case(filename: &str) -> String {
    filename.to_title_case()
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

pub(super) fn apply_interactive_reorder(filename: &str) -> Result<String> {
    // split filename into fields
    let fields: Vec<_> = filename.split(' ').collect();

    // print each substring with its index below
    let mut idx_line = String::new();
    for (idx, field) in fields.iter().enumerate() {
        // One column narrower from index 10 on, since the index is one digit wider.
        let w = if idx < 10 {
            field.len().saturating_add(1)
        } else {
            field.len()
        };
        idx_line.push_str(format!("{1:<0$}", w, idx.saturating_add(1)).as_str());
    }
    println!("    {filename}");
    println!("    {idx_line}");

    let input = crate::ocd::prompt::user_input()?;
    reorder_fields(&fields, &input)
}

/// Joins the fields named by `input`, a space-separated list of 1-based indexes.
pub(super) fn reorder_fields(fields: &[&str], input: &str) -> Result<String> {
    let mut selected = Vec::new();
    for token in input.split(' ') {
        let field = token
            .parse::<usize>()
            .ok()
            .and_then(|index| index.checked_sub(1))
            .and_then(|index| fields.get(index))
            .ok_or_else(|| {
                anyhow!(
                    "invalid field index `{token}`: expected a number from 1 to {}",
                    fields.len()
                )
            })?;
        selected.push(*field);
    }
    Ok(selected.join(" "))
}
