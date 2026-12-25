pub(super) fn is_separator(c: char) -> bool {
    c.is_whitespace() || matches!(c, '.' | '_' | '-')
}

/// Borrow slices so inversion sees the original case and digit runs retain zeros.
pub(super) fn words(stem: &str) -> impl Iterator<Item = &str> {
    stem.split(is_separator).flat_map(|mut run| {
        std::iter::from_fn(move || {
            let mut chars = run.char_indices().peekable();
            let (_, mut previous) = chars.next()?;
            let mut end = run.len();
            while let Some((offset, current)) = chars.next() {
                let acronym_end = previous.is_uppercase()
                    && current.is_uppercase()
                    && chars.peek().is_some_and(|(_, next)| next.is_lowercase());
                if acronym_end
                    || (previous.is_lowercase() && current.is_uppercase())
                    || (previous.is_numeric() && current.is_alphabetic())
                    || (previous.is_alphabetic() && current.is_numeric())
                {
                    end = offset;
                    break;
                }
                previous = current;
            }
            let (word, rest) = run.split_at(end);
            run = rest;
            Some(word)
        })
    })
}

#[test]
fn boundaries() {
    for (input, expected) in [
        ("", &[][..]),
        (" .__-\t", &[]),
        ("_hello. -world__", &["hello", "world"]),
        ("XMLHttpRequest", &["XML", "Http", "Request"]),
        ("parseJSONFile", &["parse", "JSON", "File"]),
        ("S01E02", &["S", "01", "E", "02"]),
        ("MP3Player", &["MP", "3", "Player"]),
        ("caféConLeche", &["café", "Con", "Leche"]),
        (
            "Rock & Roll O'Brien C++",
            &["Rock", "&", "Roll", "O'Brien", "C++"],
        ),
    ] {
        assert_eq!(words(input).collect::<Vec<_>>(), expected, "{input}");
    }
}
