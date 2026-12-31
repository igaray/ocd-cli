//! Draft a single input basename. Only the main editor can authorize writes.
use super::{App, Command, Event, Scope, editor::Editor, view::draw_input};
use crate::ocd::mrn::name::{Kind, Name};
use anyhow::{Result, ensure};
mod reorder;
mod view;
use super::readline::Readline;
use reorder::Reorder;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Focus {
    Filename,
    Tokens,
    Indexes,
}

impl Focus {
    const fn next(self, back: bool) -> Self {
        match (self, back) {
            (Self::Filename, false) | (Self::Indexes, true) => Self::Tokens,
            (Self::Tokens, false) | (Self::Filename, true) => Self::Indexes,
            _ => Self::Filename,
        }
    }
}
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) type Names = Arc<HashMap<PathBuf, Name>>;

pub(super) struct Filename {
    source: PathBuf,
    provenance: super::history::Edit,
    kind: Kind,
    editor: Editor,
    focus: Focus,
    reorder: Reorder,
    killed: String,
    error: Option<String>,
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
        let text = self
            .names
            .get(source)
            .map_or_else(|| original.to_owned(), Name::file_name);
        let Some(kind) = self.sources.as_ref().and_then(|s| s.kind(self.selected)) else {
            return;
        };
        self.filename = Some(Filename {
            kind,
            source: source.clone(),
            provenance: self.edits.get(source).cloned().unwrap_or_default(),
            focus: Focus::Filename,
            reorder: Reorder::new(&text, kind),
            editor: Editor::new(text),
            killed: String::new(),
            error: None,
        });
    }

    pub(super) fn filename_input(&mut self, event: Event) {
        let Some(panel) = &mut self.filename else {
            return;
        };
        match event {
            Event::Key(key) if Scope::Filename.resolve(key) == Command::Accept => {
                let name = match panel.validate() {
                    Ok(name) => name,
                    Err(e) => {
                        panel.error = Some(e.to_string());
                        return;
                    }
                };
                let source = panel.source.clone();
                let mut edit = std::mem::take(&mut panel.provenance);
                self.filename = None;
                if self.names.get(&source) == name.as_ref() {
                    return;
                }
                let names = Arc::make_mut(&mut self.names);
                if let Some(name) = name {
                    edit.name = name.file_name();
                    self.edits.insert(source.clone(), edit);
                    names.insert(source, name);
                } else {
                    self.edits.remove(&source);
                    names.remove(&source);
                }
                self.refresh(false);
            }
            other => panel.error = panel.edit(other).err().map(|e| e.to_string()),
        }
    }
}

impl Filename {
    fn validate(&self) -> Result<Option<Name>> {
        let text = &self.editor.text;
        self.check_order()?;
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
        let name = self.kind.name(Path::new(text))?;
        name.replace_in(&self.source)?;
        Ok(Some(name))
    }

    fn edit(&mut self, event: Event) -> Result<()> {
        if let Event::Key(key) = event {
            match Scope::Filename.resolve(key) {
                command @ (Command::FocusNext | Command::FocusPrevious) => {
                    self.focus = self.focus.next(command == Command::FocusPrevious);
                    return self.check_order();
                }
                Command::Restore => {
                    self.provenance = super::history::Edit::default();
                    self.editor = Editor::new(
                        self.source
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                    );
                    self.reorder = Reorder::new(&self.editor.text, self.kind);
                    return Ok(());
                }
                _ => {}
            }
        }
        match self.focus {
            Focus::Filename => {
                let changed = Readline {
                    editor: &mut self.editor,
                    killed: &mut self.killed,
                }
                .edit(event)?;
                if changed {
                    self.provenance.text = true;
                    self.provenance.order = None;
                    self.reorder = Reorder::new(&self.editor.text, self.kind);
                }
                self.check_order()?;
            }
            Focus::Tokens => {
                self.check_order()?;
                if let Event::Key(key) = event
                    && let Some(text) = self.reorder.navigate(Scope::Tokens.resolve(key))
                {
                    self.permutation();
                    self.editor = Editor::new(text);
                }
            }
            Focus::Indexes => {
                let changed = Readline {
                    editor: &mut self.reorder.indexes,
                    killed: &mut self.killed,
                }
                .edit(event)?;
                self.editor = Editor::new(self.reorder.update()?);
                if changed {
                    self.permutation();
                }
            }
        }
        Ok(())
    }

    fn permutation(&mut self) {
        self.provenance.reordered = true;
        self.provenance.order = Some(self.reorder.indexes.text.clone());
    }

    fn check_order(&self) -> Result<()> {
        if !self.reorder.tokens.is_empty() {
            self.reorder.parse_indexes()?;
        }
        Ok(())
    }
}
