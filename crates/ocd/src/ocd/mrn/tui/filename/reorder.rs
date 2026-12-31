//! A stable dictionary of stem tokens and a list of occurrences into it.
use super::{Command, Editor, Kind};
use anyhow::{Result, ensure};
use ratatui::{style::Style, text::Span};
use std::path::Path;

pub(super) struct Reorder {
    pub tokens: Vec<String>,
    pub order: Vec<usize>,
    pub selected: usize,
    pub indexes: Editor,
    extension: String,
}

impl Reorder {
    pub fn new(filename: &str, kind: Kind) -> Self {
        let stem = if filename.contains(std::path::is_separator) {
            filename
        } else {
            kind.stem(Path::new(filename))
                .and_then(|s| s.to_str())
                .unwrap_or(filename)
        };
        let extension = filename.strip_prefix(stem).unwrap_or_default().to_owned();
        let mut tokens = Vec::new();
        let mut word = String::new();
        for g in Span::raw(stem).styled_graphemes(Style::default()) {
            let part = g.symbol;
            if part.starts_with(char::is_alphanumeric) {
                word.push_str(part);
                continue;
            }
            if !word.is_empty() {
                tokens.push(std::mem::take(&mut word));
            }
            tokens.push(part.to_owned());
        }
        if !word.is_empty() {
            tokens.push(word);
        }
        let order: Vec<_> = (0..tokens.len()).collect();
        let indexes = index_line(&order);
        Self {
            tokens,
            order,
            selected: 0,
            indexes,
            extension,
        }
    }

    fn index(&self, text: &str) -> Result<usize> {
        let count = self.tokens.len();
        let index = text.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
        let Some(i) = index.filter(|&i| i < count && text.bytes().all(|b| b.is_ascii_digit()))
        else {
            anyhow::bail!("Expected a token index from 1 to {count}");
        };
        Ok(i)
    }

    pub fn parse_indexes(&self) -> Result<Vec<usize>> {
        let mut order = Vec::new();
        let mut bytes = 0usize;
        for part in self.indexes.text.split_whitespace() {
            let (start, end) = if let Some((left, right)) = part.split_once('-') {
                (self.index(left)?, self.index(right)?)
            } else {
                let i = self.index(part)?;
                (i, i)
            };
            let offset = order.len();
            for i in start.min(end)..=start.max(end) {
                bytes = bytes.saturating_add(self.tokens.get(i).map_or(0, String::len));
                ensure!(bytes <= 65_536, "Reordered filename is too long");
                order.push(i);
            }
            if start > end
                && let Some(range) = order.get_mut(offset..)
            {
                range.reverse();
            }
        }
        ensure!(!order.is_empty(), "Enter at least one token index");
        Ok(order)
    }

    pub fn update(&mut self) -> Result<String> {
        let order = self.parse_indexes()?;
        self.selected = self.selected.min(order.len().saturating_sub(1));
        self.order = order;
        Ok(self.filename())
    }

    fn filename(&self) -> String {
        let mut result = String::new();
        for token in self.order.iter().filter_map(|&id| self.tokens.get(id)) {
            result.push_str(token);
        }
        result.push_str(&self.extension);
        result
    }

    pub fn navigate(&mut self, command: Command) -> Option<String> {
        let last = self.order.len().saturating_sub(1);
        let moving = matches!(
            command,
            Command::MoveFirst | Command::MoveLast | Command::MoveLeft | Command::MoveRight
        );
        let next = match command {
            Command::First => {
                self.selected = 0;
                return None;
            }
            Command::Last => {
                self.selected = last;
                return None;
            }
            Command::MoveFirst => 0,
            Command::MoveLast => last,
            Command::PreviousToken | Command::MoveLeft => self.selected.saturating_sub(1),
            Command::NextToken | Command::MoveRight => self.selected.saturating_add(1).min(last),
            _ => return None,
        };
        let old = std::mem::replace(&mut self.selected, next);
        if !moving || old == next {
            return None;
        }
        if old < next {
            self.order.get_mut(old..=next)?.rotate_left(1);
        } else {
            self.order.get_mut(next..=old)?.rotate_right(1);
        }
        self.indexes = index_line(&self.order);
        Some(self.filename())
    }
}

fn index_line(order: &[usize]) -> Editor {
    Editor::new(
        order
            .iter()
            .map(|i| i.saturating_add(1).to_string())
            .collect::<Vec<_>>()
            .join(" "),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dotted_directories_keep_every_token_while_files_keep_the_extension() {
        let mut dir = Reorder::new("Cap. 1", Kind::Directory);
        let file = Reorder::new("Cap. 1.mkv", Kind::File);
        assert_eq!(dir.tokens, ["Cap", ".", " ", "1"]);
        assert_eq!(file.tokens, dir.tokens);
        assert_eq!(file.filename(), "Cap. 1.mkv");
        dir.indexes = Editor::new("4 3 1".into());
        assert_eq!(dir.update().unwrap(), "1 Cap");
    }

    #[test]
    fn preserves_word_runs_separators_and_extension() {
        let r = Reorder::new("Cowboy.Bebop-S01E03  Honky_Tonk.mkv", Kind::File);
        assert_eq!(
            r.tokens,
            [
                "Cowboy", ".", "Bebop", "-", "S01E03", " ", " ", "Honky", "_", "Tonk"
            ]
        );
        assert_eq!(r.indexes.text, "1 2 3 4 5 6 7 8 9 10");
        assert_eq!(r.filename(), "Cowboy.Bebop-S01E03  Honky_Tonk.mkv");
        for name in [
            ".dotfile",
            "e\u{301}-雪.txt",
            "file.",
            "a 👩‍🚀 test.jpg",
            "01_a..b",
        ] {
            assert_eq!(Reorder::new(name, Kind::File).filename(), name);
        }
    }

    #[test]
    fn ranges_expand_in_place_and_leave_the_last_valid_order_on_error() {
        let mut r = Reorder::new("A-B_C.txt", Kind::File);
        r.indexes = Editor::new("3-5 2 3-1 5-5".into());
        assert_eq!(r.update().unwrap(), "B_C-B-AC.txt");
        for invalid in [
            "1-",
            "-2",
            "0-2",
            "1-6",
            "2--1",
            "1-2-3",
            "1 - 2",
            "1-18446744073709551616",
        ] {
            r.indexes = Editor::new(invalid.into());
            assert!(r.update().is_err(), "{invalid}");
        }
        r.indexes = Editor::new("5-1 ".repeat(14_000));
        assert!(r.update().is_err());
        assert_eq!(r.filename(), "B_C-B-AC.txt");
        r.navigate(Command::MoveRight);
        assert_eq!(r.indexes.text, "4 3 5 2 3 2 1 5");
    }

    #[test]
    fn visual_moves_keep_occurrence_and_identity() {
        let mut r = Reorder::new("A-B.jpg", Kind::File);
        r.navigate(Command::NextToken);
        assert_eq!(r.navigate(Command::MoveLeft).as_deref(), Some("-AB.jpg"));
        assert_eq!(r.indexes.text, "2 1 3");
        assert_eq!(r.navigate(Command::MoveLast).as_deref(), Some("AB-.jpg"));
        assert_eq!(r.indexes.text, "1 3 2");
        assert_eq!(r.navigate(Command::MoveFirst).as_deref(), Some("-AB.jpg"));
        assert_eq!(r.navigate(Command::MoveRight).as_deref(), Some("A-B.jpg"));
    }

    #[test]
    fn indexes_can_omit_restore_and_repeat_without_changing_dictionary() {
        let mut r = Reorder::new("A-B.txt", Kind::File);
        for (indexes, name) in [("3", "B.txt"), ("3 2 1", "B-A.txt"), ("1 3 1", "ABA.txt")] {
            r.indexes = Editor::new(indexes.to_owned());
            assert_eq!(r.update().unwrap(), name);
        }
        for invalid in ["", "0", "4", "x", "1 -2", "9999999999999999999999999999999"] {
            r.indexes = Editor::new(invalid.to_owned());
            assert!(r.update().is_err());
            assert_eq!(r.filename(), "ABA.txt");
        }
    }
}
