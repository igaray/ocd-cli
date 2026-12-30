use super::{Event, KeyCode, KeyModifiers, editor::Editor};
use anyhow::Result;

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
                    'w' => e
                        .prefix()
                        .trim_end()
                        .trim_end_matches(|c: char| !c.is_whitespace())
                        .len(),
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
        }
    }

    fn word(&mut self, c: char) {
        let e = &mut *self.editor;
        let separator = |c: char| !c.is_alphanumeric();
        let suffix = e.text.get(e.cursor..).unwrap_or_default();
        let end = e.text.len().saturating_sub(
            suffix
                .trim_start_matches(separator)
                .trim_start_matches(char::is_alphanumeric)
                .len(),
        );
        match c {
            'b' => {
                e.cursor = e
                    .prefix()
                    .trim_end_matches(separator)
                    .trim_end_matches(char::is_alphanumeric)
                    .len();
            }
            'f' => e.cursor = end,
            'd' => {
                let start = e.cursor;
                self.kill(start, end);
            }
            _ => {}
        }
    }
}
