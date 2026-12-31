use super::{Command, Event, Scope, editor::Editor};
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
        let command = Scope::Readline.event(&event);
        let e = &mut *self.editor;
        match command {
            Command::Unbound => {
                e.edit(event)?;
            }
            Command::PreviousWord | Command::NextWord | Command::CutNext => self.word(command),
            Command::CutStart | Command::CutEnd | Command::CutPrevious => {
                let start = match command {
                    Command::CutStart => 0,
                    Command::CutPrevious => previous_word(e.prefix(), |c| !c.is_whitespace()),
                    _ => e.cursor,
                };
                let end = if command == Command::CutEnd {
                    e.text.len()
                } else {
                    e.cursor
                };
                self.kill(start, end);
            }
            Command::Yank => {
                e.edit(Event::Paste(self.killed.clone()))?;
            }
            other => {
                e.command(other)?;
            }
        }
        Ok(())
    }

    fn kill(&mut self, start: usize, end: usize) {
        if start < end {
            *self.killed = self.editor.text.drain(start..end).collect();
            self.editor.cursor = start;
            self.editor.align_cursor();
        }
    }

    fn word(&mut self, command: Command) {
        let e = &mut *self.editor;
        let suffix = e.text.get(e.cursor..).unwrap_or_default();
        let word = |g: &&str| g.chars().next().is_some_and(char::is_alphanumeric);
        let end = suffix
            .graphemes(true)
            .skip_while(|g| !word(g))
            .take_while(word)
            .fold(e.cursor, |n, g| n.saturating_add(g.len()));
        match command {
            Command::PreviousWord => e.cursor = previous_word(e.prefix(), char::is_alphanumeric),
            Command::NextWord => e.cursor = end,
            Command::CutNext => {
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
