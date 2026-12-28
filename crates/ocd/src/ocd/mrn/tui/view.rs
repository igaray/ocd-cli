use super::{App, editor::Editor};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};
use std::path::{Path, PathBuf};
use unicode_width::UnicodeWidthStr;

// Keep the filename visible even when a deep parent path fills the pane.
fn fit(s: &str, width: usize) -> String {
    if s.width() <= width {
        return s.to_owned();
    }
    let mut room = width.saturating_sub(1);
    let mut start = s.len();
    for (i, c) in s.char_indices().rev() {
        let Some(next) = room.checked_sub(unicode_width::UnicodeWidthChar::width(c).unwrap_or(0))
        else {
            break;
        };
        room = next;
        start = i;
    }
    format!("…{}", s.get(start..).unwrap_or_default())
}

fn safe(s: &str) -> String {
    let mut result = String::new();
    for c in s.chars() {
        if c.is_control() || c == '\\' {
            result.extend(c.escape_default());
        } else {
            result.push(c);
        }
    }
    result
}

impl App {
    pub(super) fn files(&self) -> &[PathBuf] {
        self.sources.as_ref().map_or(&[], |s| s.files.as_slice())
    }

    fn name(&self, path: &Path) -> String {
        let root = super::super::root(&self.config);
        safe(
            &path
                .strip_prefix(root)
                .unwrap_or(path)
                .display()
                .to_string(),
        )
    }

    pub(super) fn pair(&self, path: &Path) -> (String, String, bool) {
        let change = self
            .preview
            .as_ref()
            .filter(|p| p.error.is_none())
            .and_then(|p| p.plan.as_ref())
            .or(self.last_good.as_ref())
            .and_then(|p| p.changes.get(path));
        let original = self.name(path);
        let target = change.map_or_else(|| original.clone(), |c| self.name(&c.destination));
        (original, target, change.is_some())
    }

    fn rows(&self, f: &mut Frame, area: Rect) {
        if self.detail {
            let mut text = self
                .preview
                .as_ref()
                .and_then(|p| p.error.as_ref())
                .map_or_else(String::new, |s| {
                    s.lines().map(safe).collect::<Vec<_>>().join("\n")
                });
            if let Some(path) = self.files().get(self.selected) {
                let (a, b, _) = self.pair(path);
                let label = self.last_good.as_ref().map_or("Final", |_| "Last valid");
                text = format!("Original: {a}\n{label}: {b}\n\n{text}");
            }
            f.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }), area);
            return;
        }
        let [left, right] = Layout::horizontal([Constraint::Percentage(50); 2]).areas(area);
        let height = usize::from(area.height);
        let start = self.selected.saturating_add(1).saturating_sub(height);
        let width = self.files().len().to_string().len();
        let mut originals = Vec::new();
        let mut finals = Vec::new();
        for (i, path) in self.files().iter().enumerate().skip(start).take(height) {
            let (a, b, changed) = self.pair(path);
            let a = fit(
                &a,
                usize::from(left.width).saturating_sub(width.saturating_add(3)),
            );
            let b = fit(&b, usize::from(right.width).saturating_sub(2));
            let highlighted = Style::new().white().on_black();
            let (mark, original, result) = match (i == self.selected, changed) {
                (true, false) => ("›", highlighted, highlighted),
                (true, true) => ("›", highlighted, highlighted.on_green()),
                (false, true) => (" ", Style::new(), Style::new().green()),
                (false, false) => (" ", Style::new(), Style::new()),
            };
            originals.push(Line::styled(
                format!("{mark} {:>width$} {a}", i.saturating_add(1)),
                original,
            ));
            finals.push(Line::from(vec![Span::raw("│ "), Span::styled(b, result)]));
        }
        finals.resize_with(height, || Line::from("│"));
        f.render_widget(Paragraph::new(originals), left);
        f.render_widget(Paragraph::new(finals), right);
    }

    fn status(&self) -> Line<'static> {
        if let Some(msg) = &self.message {
            return safe(msg).into();
        }
        if self.detail {
            return "Details · Esc back".into();
        }
        if let Some((label, _)) = self.scope.as_ref().and_then(super::Scope::field) {
            return format!("{label} · Tab next · Enter set · Esc discard").into();
        }
        let retained = if self.last_good.is_some() {
            " · last valid preview"
        } else {
            ""
        };
        let Some(p) = &self.preview else {
            return format!("Checking…{retained}").into();
        };
        if let Some(e) = &p.error {
            return Line::from(vec![
                Span::raw("ERROR").red(),
                Span::raw(format!(
                    " · {}{retained} · F2 details",
                    safe(&e.replace('\n', " "))
                )),
            ]);
        }
        let n = p.plan.as_ref().map_or(0, |p| p.changes.len());
        let action = if n == 0 {
            "No changes".to_owned()
        } else if self.config.dry_run {
            format!("Ready · Enter dry run {n}")
        } else {
            format!("Ready · Enter apply {n}")
        };
        format!(
            "{action}{}{}",
            if self.config.git { " · git" } else { "" },
            if self.config.undo { " · undo" } else { "" }
        )
        .into()
    }

    pub(super) fn render(&mut self, f: &mut Frame) {
        let area = f.area();
        let [rows, bar, input] = Layout::vertical([
            Constraint::Min(0),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(area);
        self.rows(f, rows);
        let mut status = self.status();
        self.visible = rows.height > 0 && status.width() <= usize::from(area.width);
        let c = &self.config;
        if !self.visible
            && self.preview.as_ref().is_some_and(|p| p.error.is_none())
            && self.scope.is_none()
            && self.message.is_none()
            && !self.detail
        {
            status = "Resize to review".into();
        } else {
            status.push_span(format!(
                " · {} files · {} · {:?} · {} · {} · ^F scope · ^R refresh · Esc quit",
                self.files().len(),
                safe(&c.traversal.dir.display().to_string()),
                c.mode,
                safe(c.glob.as_deref().unwrap_or("*")),
                c.ordering.label()
            ));
        }
        f.render_widget(status, bar);
        let editor = self
            .scope
            .as_ref()
            .and_then(super::Scope::field)
            .map_or(&self.editor, |(_, e)| e);
        draw_input(f, input, editor);
    }
}

fn draw_input(f: &mut Frame, area: Rect, e: &Editor) {
    let col = u16::try_from(e.prefix().width())
        .unwrap_or(u16::MAX)
        .saturating_add(2);
    let offset = col.saturating_sub(area.width.saturating_sub(1));
    f.render_widget(
        Paragraph::new(format!("› {}", e.text.replace(char::is_control, "�"))).scroll((0, offset)),
        area,
    );
    if area.width > 0 && area.height > 0 {
        f.set_cursor_position((col.saturating_sub(offset), area.y));
    }
}
