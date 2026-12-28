//! Draft a single input basename. Only the main editor can authorize writes.
use super::{App, Event, KeyCode, KeyModifiers, editor::Editor, view::draw_input};
use crate::ocd::mrn::name::Name;
use anyhow::{Result, ensure};
use ratatui::{
    Frame,
    layout::Rect,
    style::Stylize,
    text::{Line, Span},
    widgets::{Block, BorderType, Clear},
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) type Names = Arc<HashMap<PathBuf, Name>>;

pub(super) struct Filename {
    source: PathBuf,
    editor: Editor,
    killed: String,
    error: Option<String>,
    visible: bool,
}

impl App {
    pub(super) fn open_filename(&mut self) {
        if self.completed {
            return;
        }
        let Some(source) = self.files().get(self.selected) else {
            return;
        };
        let Some(original) = source.file_name().and_then(|s| s.to_str()) else {
            self.message = Some(super::Problem::Message(
                "Filename is not UTF-8; Ctrl-R to refresh".into(),
            ));
            return;
        };
        self.filename = Some(Filename {
            source: source.clone(),
            editor: Editor::new(
                self.names
                    .get(source)
                    .map_or_else(|| original.to_owned(), Name::file_name),
            ),
            killed: String::new(),
            error: None,
            visible: false,
        });
    }

    pub(super) fn filename_input(&mut self, event: Event) {
        let Some(panel) = &mut self.filename else {
            return;
        };
        match event {
            Event::Key(key) if key.code == KeyCode::Esc => self.filename = None,
            Event::Key(key) if key.code == KeyCode::Enter && panel.visible => {
                let name = match panel.validate() {
                    Ok(name) => name,
                    Err(e) => {
                        panel.error = Some(e.to_string());
                        return;
                    }
                };
                let source = panel.source.clone();
                self.filename = None;
                if self.names.get(&source) == name.as_ref() {
                    return;
                }
                let names = Arc::make_mut(&mut self.names);
                if let Some(name) = name {
                    names.insert(source, name);
                } else {
                    names.remove(&source);
                }
                self.refresh(false);
            }
            other if panel.visible => panel.error = panel.edit(other).err().map(|e| e.to_string()),
            _ => {}
        }
    }
}

impl Filename {
    fn validate(&self) -> Result<Option<Name>> {
        let text = &self.editor.text;
        if self.source.file_name() == Some(std::ffi::OsStr::new(text)) {
            return Ok(None);
        }
        ensure!(
            !text.is_empty()
                && !text.contains(std::path::is_separator)
                && !text.chars().any(char::is_control)
                && text != "."
                && text != "..",
            "Enter a single filename, not a path"
        );
        let name = Name::of(Path::new(text))?;
        name.replace_in(&self.source)?;
        Ok(Some(name))
    }

    fn edit(&mut self, event: Event) -> Result<()> {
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
        let e = &mut self.editor;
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
            'r' => {
                *e = Editor::new(
                    self.source
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                );
                return Ok(());
            }
            _ => return Ok(()),
        };
        e.edit(Event::Key(super::KeyEvent::new(code, KeyModifiers::NONE)))?;
        Ok(())
    }

    fn kill(&mut self, start: usize, end: usize) {
        if start < end {
            self.killed = self.editor.text.drain(start..end).collect();
            self.editor.cursor = start;
        }
    }

    fn word(&mut self, c: char) {
        let e = &mut self.editor;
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

    pub(super) fn draw(&mut self, f: &mut Frame) {
        let screen = f.area();
        self.visible = screen.width >= 24 && screen.height >= 5;
        if !self.visible {
            f.render_widget(Clear, screen);
            f.render_widget("Resize to edit filename", screen);
            return;
        }
        let width = screen.width.min(78);
        let height = if self.error.is_some() { 4 } else { 3 };
        let area = Rect::new(
            screen.width.saturating_sub(width) / 2,
            screen.height.saturating_sub(height) / 2,
            width,
            height,
        );
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .title(Line::from(" Edit filename ").centered().bold());
        let mut input = block.inner(area);
        input.height = 1;
        f.render_widget(Clear, area);
        f.render_widget(block, area);
        draw_input(f, input, &self.editor, true);
        if let Some(error) = &self.error {
            input.y = input.y.saturating_add(1);
            f.render_widget(
                Line::from(vec![Span::raw("ERROR ").red(), Span::raw(error)]),
                input,
            );
        }
    }
}
