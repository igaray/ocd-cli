use super::{Event, KeyCode, KeyModifiers, editor::Editor};
use anyhow::Result;
use unicode_segmentation::UnicodeSegmentation;

pub(super) struct Readline<'a> {
    pub editor: &'a mut Editor,
    pub killed: &'a mut String,
}

impl Readline<'_> {
    pub fn edit(&mut self, event: Event) -> Result<bool> {
        // Each operation only inserts, removes, or moves the cursor.
        let len = self.editor.text.len();
        self.apply(event)?;
        Ok(len != self.editor.text.len())
    }

    fn apply(&mut self, event: Event) -> Result<()> {
        if let Event::Key(key) = event
            && let KeyCode::Char(c) = key.code
        {
            match key.modifiers {
                KeyModifiers::CONTROL => return self.control(c),
                KeyModifiers::ALT => {
                    self.word(c);
                    return Ok(());
                }
                _ => {}
            }
        }
        self.editor.edit(event)?;
        Ok(())
    }

    fn control(&mut self, c: char) -> Result<()> {
        let e = &mut *self.editor;
        let code = match c {
            'a' => KeyCode::Home,
            'e' => KeyCode::End,
            'b' => KeyCode::Left,
            'f' => KeyCode::Right,
            'h' => KeyCode::Backspace,
            'd' => KeyCode::Delete,
            'u' | 'k' | 'w' => {
                let start = match c {
                    'u' => 0,
                    'w' => previous_word(e.prefix(), |c| !c.is_whitespace()),
                    _ => e.cursor,
                };
                self.kill(
                    start,
                    if c == 'k' {
                        self.editor.text.len()
                    } else {
                        self.editor.cursor
                    },
                );
                return Ok(());
            }
            'y' => {
                e.edit(Event::Paste(self.killed.clone()))?;
                return Ok(());
            }
            _ => return Ok(()),
        };
        e.edit(Event::Key(super::KeyEvent::new(code, KeyModifiers::NONE)))?;
        Ok(())
    }

    fn kill(&mut self, start: usize, end: usize) {
        if start < end {
            *self.killed = self.editor.text.drain(start..end).collect();
            self.editor.cursor = start;
            self.editor.align_cursor();
        }
    }

    fn word(&mut self, c: char) {
        let e = &mut *self.editor;
        let suffix = e.text.get(e.cursor..).unwrap_or_default();
        let word = |g: &&str| g.chars().next().is_some_and(char::is_alphanumeric);
        let end = suffix
            .graphemes(true)
            .skip_while(|g| !word(g))
            .take_while(word)
            .fold(e.cursor, |n, g| n.saturating_add(g.len()));
        match c {
            'b' => e.cursor = previous_word(e.prefix(), char::is_alphanumeric),
            'f' => e.cursor = end,
            'd' => {
                let start = e.cursor;
                self.kill(start, end);
            }
            _ => {}
        }
    }
}

fn previous_word(text: &str, is_word: impl Fn(char) -> bool) -> usize {
    let word = |g: &&str| g.chars().next().is_some_and(&is_word);
    text.grapheme_indices(true)
        .rev()
        .skip_while(|(_, g)| !word(g))
        .take_while(|(_, g)| word(g))
        .last()
        .map_or(0, |(i, _)| i)
}
