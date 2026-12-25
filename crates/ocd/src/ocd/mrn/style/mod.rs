//! Formatting modes of the MRN style instruction.
use super::program::Separator;
use super::transform::apply_sanitize;

impl Style {
    pub(super) fn apply(self, stem: &str) -> String {
        match self {
            Self::Sanitize => apply_sanitize(stem),
            Self::Characters(case) => case.characters(stem),
            Self::Words {
                capitalization,
                separator,
            } => {
                let mut result = String::with_capacity(stem.len());
                if stem.starts_with('.') {
                    result.push('.');
                }
                let join = separator.map_or("", Separator::as_str);
                let mut first = true;
                for (index, word) in words::words(stem).enumerate() {
                    if index != 0 {
                        result.push_str(join);
                    }
                    capitalization.append(&mut result, word, &mut first);
                }
                result
            }
        }
    }
}

#[test]
fn word_styles() {
    use Capitalization::{Camel, Invert, Lower, Sentence, Title, Upper};
    for (capitalization, parts) in [
        (Lower, ["http", "file", "02", "name"]),
        (Upper, ["HTTP", "FILE", "02", "NAME"]),
        (Invert, ["http", "fILE", "02", "NAME"]),
        (Sentence, ["Http", "file", "02", "name"]),
        (Title, ["Http", "File", "02", "Name"]),
        (Camel, ["http", "File", "02", "Name"]),
    ] {
        for (separator, join) in [
            (None, ""),
            (Some(Separator::Space), " "),
            (Some(Separator::Dash), "-"),
            (Some(Separator::Period), "."),
            (Some(Separator::Underscore), "_"),
        ] {
            let style = Style::Words {
                capitalization,
                separator,
            };
            assert_eq!(
                style.apply(".HTTPFile02__name"),
                format!(".{}", parts.join(join)),
                "{style:?}"
            );
        }
    }
}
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
