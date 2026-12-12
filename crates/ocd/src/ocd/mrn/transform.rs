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

pub(super) fn apply_insert(filename: &str, text: &str, position: &Position) -> String {
    let mut new = String::from(filename);
    match position {
        Position::End => new.push_str(text),
        Position::Index(index) if index >= &new.len() => new.push_str(text),
        Position::Index(index) => new.insert_str(*index, text),
    }
    new
}

pub(super) fn apply_delete(filename: &str, from_idx: usize, to: &Position) -> String {
    // This was the previous implementation:
    // let mut filename2 = String::new();
    // let filename1: Vec<char> = filename.chars().collect();
    // for (idx, chr) in filename1.iter().enumerate() {
    //     match to {
    //         Position::End => {
    //             if !(from <= idx) {
    //                 filename2.push(*chr);
    //             }
    //         }
    //         Position::Index { value } => {
    //             if !((from <= idx) && (idx <= *value)) {
    //                 filename2.push(*chr);
    //             }
    //         }
    //     }
    // }
    // filename2
    let to_idx = match *to {
        Position::End => filename.len(),
        Position::Index(value) => {
            if value > filename.len() {
                filename.len()
            } else {
                value
            }
        }
    };
    let mut s = String::from(filename);
    s.replace_range(from_idx..to_idx, "");
    s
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
