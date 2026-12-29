//! Browse directories without changing the process working directory.
use super::super::KeyCode;
use super::super::view::panel_block;
use ratatui::{
    Frame,
    layout::Rect,
    style::Stylize,
    text::Line,
    widgets::{Clear, List, ListState},
};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub(super) struct Browser {
    path: PathBuf,
    entries: Vec<PathBuf>,
    state: ListState,
    page: usize,
    error: Option<String>,
}

pub(super) enum Choice {
    Stay,
    Cancel,
    Select(PathBuf),
}

impl Browser {
    pub(super) fn open(dir: &Path) -> io::Result<Self> {
        let mut path = std::path::absolute(dir)?;
        while !path.is_dir() {
            if !path.pop() {
                return Err(io::ErrorKind::NotFound.into());
            }
        }
        Self::load(path)
    }

    fn load(path: PathBuf) -> io::Result<Self> {
        let mut children = Vec::new();
        for entry in fs::read_dir(&path)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                children.push(entry.path());
            }
        }
        children.sort();
        let mut entries = vec![path.clone()];
        entries.extend(path.parent().map(Path::to_owned));
        entries.extend(children);
        Ok(Self {
            path,
            entries,
            state: ListState::default().with_selected(Some(0)),
            error: None,
            page: 1,
        })
    }

    fn visit(&mut self, path: PathBuf) {
        match Self::load(path) {
            Ok(mut next) => {
                if next.path == self.path.parent().unwrap_or(&self.path)
                    && let Some(i) = next.entries.iter().position(|p| p == &self.path)
                {
                    next.state.select(Some(i));
                }
                *self = next;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    pub(super) fn input(&mut self, key: KeyCode) -> Choice {
        let i = self.state.selected().unwrap_or_default();
        let Some(path) = self.entries.get(i).cloned() else {
            return Choice::Stay;
        };
        let last = self.entries.len().saturating_sub(1);
        self.error = None;
        match key {
            KeyCode::Esc => return Choice::Cancel,
            KeyCode::Char(' ') => return Choice::Select(path),
            KeyCode::Enter if i == 0 => return Choice::Select(path),
            KeyCode::Enter | KeyCode::Right => self.visit(path),
            KeyCode::Backspace | KeyCode::Left => {
                if let Some(parent) = self.path.parent() {
                    self.visit(parent.to_owned());
                }
            }
            KeyCode::Up => self.state.select(Some(i.saturating_sub(1))),
            KeyCode::Down => self.state.select(Some(i.saturating_add(1).min(last))),
            KeyCode::PageUp => self.state.select(Some(i.saturating_sub(self.page))),
            KeyCode::PageDown => self
                .state
                .select(Some(i.saturating_add(self.page).min(last))),
            KeyCode::Home => self.state.select(Some(0)),
            KeyCode::End => self.state.select(Some(last)),
            _ => {}
        }
        Choice::Stay
    }

    pub(super) fn draw(&mut self, f: &mut Frame, area: Rect) {
        f.render_widget(Clear, area);
        let block = panel_block("Select directory").title_bottom(
            Line::from(" Enter open   Left parent   Space select   Esc cancel ").centered(),
        );
        let inner = block.inner(area);
        f.render_widget(block, area);
        let [header, body, footer] = ratatui::layout::Layout::vertical([
            ratatui::layout::Constraint::Length(1),
            ratatui::layout::Constraint::Min(1),
            ratatui::layout::Constraint::Length(1),
        ])
        .areas(inner);
        self.page = usize::from(body.height).max(1);
        f.render_widget(
            super::super::view::fit(
                &self.path.to_string_lossy().replace(char::is_control, "?"),
                usize::from(header.width),
            ),
            header,
        );
        let items = self.entries.iter().map(|p| {
            if p == &self.path {
                return ".   Select this directory".to_owned();
            }
            if Some(p.as_path()) == self.path.parent() {
                return "..".to_owned();
            }
            p.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .replace(char::is_control, "?")
        });
        f.render_stateful_widget(
            List::new(items).highlight_style(ratatui::style::Style::new().reversed()),
            body,
            &mut self.state,
        );
        if let Some(error) = &self.error {
            f.render_widget(error.as_str().red(), footer);
        }
    }
}
