use super::Capitalization;
use super::words::is_separator;

impl Capitalization {
    /// Keep punctuation and spacing verbatim. Only explicit separators start
    /// a new word here; case and numeric boundaries require a join argument.
    pub(super) fn characters(self, stem: &str) -> String {
        // Whole-string casing preserves contextual mappings such as Greek final sigma.
        match self {
            Self::Lower => return stem.to_lowercase(),
            Self::Upper => return stem.to_uppercase(),
            _ => {}
        }
        let mut result = String::with_capacity(stem.len());
        let mut first = true;
        for part in stem.split_inclusive(is_separator) {
            self.append(&mut result, part, &mut first);
        }
        result
    }

    /// A numeric or punctuation-only part doesn't consume the first cased word.
    pub(super) fn append(self, result: &mut String, part: &str, first: &mut bool) {
        let mut initial = true;
        for c in part.chars() {
            if !c.is_lowercase() && !c.is_uppercase() {
                result.push(c);
                continue;
            }
            let upper = match self {
                Self::Lower => false,
                Self::Upper => true,
                Self::Invert => c.is_lowercase(),
                Self::Title => initial,
                Self::Sentence => *first,
                Self::Camel => initial && !*first,
            };
            if upper {
                result.extend(c.to_uppercase());
            } else {
                result.extend(c.to_lowercase());
            }
            initial = false;
            *first = false;
        }
    }
}

#[test]
fn characters_keep_original_boundaries() {
    use Capitalization::{Camel, Invert, Lower, Sentence, Title, Upper};
    assert_eq!(Lower.characters("ΟΣ"), "ος");
    for (case, expected) in [
        (Lower, "übercool__good- bye"),
        (Upper, "ÜBERCOOL__GOOD- BYE"),
        (Invert, "ÜBERcOOL__good- bYE"),
        (Title, "Übercool__Good- Bye"),
        (Sentence, "Übercool__good- bye"),
        (Camel, "übercool__Good- Bye"),
    ] {
        assert_eq!(case.characters("überCool__GOOD- Bye"), expected);
    }
}
