use super::{Command, Event, Scope};
use anyhow::{Result, bail};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone)]
pub(super) struct Editor {
    pub text: String,
    pub cursor: usize,
}
impl Editor {
    pub const fn new(text: String) -> Self {
        Self {
            cursor: text.len(),
            text,
        }
    }
    pub fn prefix(&self) -> &str {
        self.text.get(..self.cursor).unwrap_or_default()
    }
    fn left(&self) -> usize {
        self.prefix()
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(i, _)| i)
    }
    fn right(&self) -> usize {
        self.text
            .get(self.cursor..)
            .and_then(|s| s.graphemes(true).next())
            .map_or(self.cursor, |c| self.cursor.saturating_add(c.len()))
    }
    // Text on opposite sides of a splice can become one cluster.
    pub(super) fn align_cursor(&mut self) {
        if self.cursor > 0 && self.cursor < self.text.len() {
            self.cursor = self
                .text
                .grapheme_indices(true)
                .map(|(i, _)| i)
                .find(|&i| i >= self.cursor)
                .unwrap_or(self.text.len());
        }
    }

    pub(super) fn jump(&mut self, forward: bool, program: Option<&super::super::program::Program>) {
        self.cursor = if let Some(program) = program {
            self.jump_to(forward, program.spans.iter().map(|span| span.start))
        } else {
            // Incomplete rules: use whitespace-delimited word starts.
            let mut space = true;
            let words = self.text.grapheme_indices(true).filter_map(|(i, g)| {
                let c = g.chars().next()?;
                let start = space && !c.is_whitespace();
                space = c.is_whitespace();
                start.then_some(i)
            });
            self.jump_to(forward, words)
        };
    }

    fn jump_to(&self, forward: bool, mut starts: impl Iterator<Item = usize>) -> usize {
        if forward {
            starts
                .find(|&start| start > self.cursor)
                .unwrap_or(self.text.len())
        } else {
            starts
                .take_while(|&start| start < self.cursor)
                .last()
                .unwrap_or(0)
        }
    }

    pub fn edit(&mut self, event: Event) -> Result<bool> {
        match event {
            Event::Paste(text) => self.insert(paste_text(&text)),
            Event::Key(key) => self.command(Scope::Text.resolve(key)),
            _ => Ok(false),
        }
    }
    pub(super) fn command(&mut self, command: Command) -> Result<bool> {
        match command {
            Command::Insert(c) => self.insert(&c.to_string()),
            Command::Backspace if self.cursor > 0 => {
                let end = self.cursor;
                self.cursor = self.left();
                self.text.drain(self.cursor..end);
                self.align_cursor();
                Ok(true)
            }
            Command::Delete if self.cursor < self.text.len() => {
                self.text.drain(self.cursor..self.right());
                self.align_cursor();
                Ok(true)
            }
            code => {
                self.cursor = match code {
                    Command::CharLeft => self.left(),
                    Command::CharRight => self.right(),
                    Command::Start => 0,
                    Command::End => self.text.len(),
                    _ => self.cursor,
                };
                Ok(false)
            }
        }
    }
    fn insert(&mut self, insert: &str) -> Result<bool> {
        if insert.is_empty() {
            return Ok(false);
        }
        if insert.chars().any(char::is_control) {
            bail!("Paste one line only; edit to resume");
        }
        self.text.insert_str(self.cursor, insert);
        self.cursor = self.cursor.saturating_add(insert.len());
        self.align_cursor();
        Ok(true)
    }
}

// Drop one copied line ending, never whitespace or additional lines.
fn paste_text(text: &str) -> &str {
    let text = text.strip_suffix('\n').unwrap_or(text);
    text.strip_suffix('\r').unwrap_or(text)
}
