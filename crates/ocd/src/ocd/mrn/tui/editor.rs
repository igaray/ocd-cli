use super::{Event, KeyCode, KeyModifiers};
use anyhow::{Result, bail};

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
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }
    fn right(&self) -> usize {
        self.text
            .get(self.cursor..)
            .and_then(|s| s.chars().next())
            .map_or(self.cursor, |c| self.cursor.saturating_add(c.len_utf8()))
    }
    pub(super) fn jump(&mut self, forward: bool, program: Option<&super::super::program::Program>) {
        self.cursor = if let Some(program) = program {
            self.jump_to(forward, program.spans.iter().map(|span| span.start))
        } else {
            // Incomplete rules: use whitespace-delimited word starts.
            let mut space = true;
            let words = self.text.char_indices().filter_map(|(i, c)| {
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
        let insert = match event {
            Event::Paste(text) => paste_text(&text).to_owned(),
            Event::Key(k) => match k.code {
                KeyCode::Char(c)
                    if !k
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    c.to_string()
                }
                KeyCode::Backspace if self.cursor > 0 => {
                    self.cursor = self.left();
                    self.text.remove(self.cursor);
                    return Ok(true);
                }
                KeyCode::Delete if self.cursor < self.text.len() => {
                    self.text.remove(self.cursor);
                    return Ok(true);
                }
                code => {
                    self.cursor = match code {
                        KeyCode::Left => self.left(),
                        KeyCode::Right => self.right(),
                        KeyCode::Home => 0,
                        KeyCode::End => self.text.len(),
                        _ => self.cursor,
                    };
                    return Ok(false);
                }
            },
            _ => return Ok(false),
        };
        if insert.is_empty() {
            return Ok(false);
        }
        if insert.chars().any(char::is_control) {
            bail!("Paste one line only; edit to resume");
        }
        self.text.insert_str(self.cursor, &insert);
        self.cursor = self.cursor.saturating_add(insert.len());
        Ok(true)
    }
}

// Drop one copied line ending, never whitespace or additional lines.
fn paste_text(text: &str) -> &str {
    let text = text.strip_suffix('\n').unwrap_or(text);
    text.strip_suffix('\r').unwrap_or(text)
}
