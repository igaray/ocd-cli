use super::{App, Dialog, editor::Editor};
use crate::ocd::options::Mode;
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph},
};
use std::path::{Path, PathBuf};
use unicode_width::UnicodeWidthStr;

pub(super) fn panel_block(title: &str) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .title(Line::from(format!(" {title} ")).centered().bold())
}

// Keep the filename visible even when a deep parent path fills the pane.
pub(super) fn fit(s: &str, width: usize) -> String {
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

    fn dialog(&self, f: &mut Frame, area: Rect, dialog: &Dialog) {
        let [_, middle, _] = Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length(area.height.min(14)),
            Constraint::Fill(1),
        ])
        .areas(area);
        let [_, box_area, _] = Layout::horizontal([
            Constraint::Fill(1),
            Constraint::Length(area.width.min(90)),
            Constraint::Fill(1),
        ])
        .areas(middle);
        let title = match dialog {
            Dialog::Details => "Details",
            Dialog::Diagnostic => "Diagnostics",
        };
        let block = panel_block(title);
        let inner = block.inner(box_area);
        f.render_widget(Clear, box_area);
        f.render_widget(block, box_area);
        match dialog {
            Dialog::Details => self.paths(f, inner),
            Dialog::Diagnostic => {
                if let Some(problem) = self.diagnostic() {
                    problem.draw(f, inner, &self.editor.text);
                } else if self.preview.is_some() {
                    f.render_widget("valid program", inner);
                } else {
                    f.render_widget("checking program", inner);
                }
            }
        }
    }

    fn paths(&self, f: &mut Frame, area: Rect) {
        let Some(path) = self.files().get(self.selected) else {
            return;
        };
        let (original, result, _) = self.pair(path);
        let label = self.last_good.as_ref().map_or("Final", |_| "Last valid");
        let [titles, values] =
            Layout::horizontal([Constraint::Length(12), Constraint::Min(1)]).areas(area);
        let mut labels = Vec::new();
        let mut lines = Vec::new();
        let mut details = vec![("Original", original)];
        if let Some(name) = self.names.get(path) {
            details.push(("Edited", safe(&name.file_name())));
        }
        details.push((label, result));
        for (title, value) in details {
            labels.resize(lines.len(), "");
            labels.push(title);
            lines.extend(wrap_line(value, usize::from(values.width)));
        }
        f.render_widget(Paragraph::new(labels.join("\n")), titles);
        f.render_widget(Paragraph::new(lines), values);
    }

    fn evaluation(&self) -> (Span<'static>, String) {
        let (state, count) = if self.diagnostic().is_some() {
            (Span::raw("ERROR").red(), 0)
        } else if let Some(p) = &self.preview {
            (
                Span::raw(if self.completed { "DONE" } else { "READY" }),
                p.plan.as_ref().map_or(0, |p| p.changes.len()),
            )
        } else {
            (Span::raw("CHECKING"), 0)
        };
        let changes = if count == 0 {
            String::new()
        } else {
            format!("CHANGES: {count}")
        };
        (state, changes)
    }

    pub(super) fn status(&self, width: usize) -> Option<Line<'static>> {
        let c = &self.config;
        let mode = match c.mode {
            Mode::Files => "FILE",
            Mode::Directories => "DIR",
            Mode::All => "ALL",
        };
        let flags = format!(
            "{} {} {}",
            if c.execution.git { "GIT" } else { "   " },
            if c.execution.undo { "UNDO" } else { "    " },
            if c.execution.dry_run { "DRY" } else { "   " }
        );
        let (state, changes) = self.evaluation();
        // Only the filter and root share spare columns. An edit must never
        // move any field, including when the count or state disappears.
        let gap = if width < 92 { "" } else { " " };
        let fixed = "STATUS: ";
        let mode = format!(" {mode:<4} ");
        let options = format!("{flags} SORT:{gap}{:<8}", c.ordering.label());
        let count_width = self
            .files()
            .len()
            .to_string()
            .len()
            .max(4)
            .saturating_add(9);
        let state_width = 9_usize;
        let reserved = fixed
            .width()
            .saturating_add(mode.width())
            .saturating_add(options.width())
            .saturating_add(state_width)
            .saturating_add(count_width);
        let spare = width.checked_sub(reserved)?;
        if spare < 4 {
            return None;
        }
        let filter_width = spare.saturating_sub(if width < 92 { 3 } else { 7 }).min(18);
        let filter = match &c.glob {
            Some(glob) if filter_width >= 10 => format!(
                "FILTER:{gap}{}",
                fit(
                    &safe(glob),
                    filter_width.saturating_sub(8).saturating_sub(gap.len())
                )
            ),
            Some(_) => return None,
            None => String::new(),
        };
        let root_width = spare.saturating_sub(filter_width).saturating_sub(1);
        let root = fit(&safe(&c.traversal.dir.display().to_string()), root_width);
        let mut line = Line::from(fixed);
        let padding = state_width.saturating_sub(state.width());
        line.push_span(state);
        line.push_span(" ".repeat(padding));
        line.push_span(padded(changes, count_width));
        line.push_span(mode);
        line.push_span(padded(filter, filter_width));
        line.push_span(options);
        line.push_span(
            " ".repeat(
                width
                    .saturating_sub(line.width())
                    .saturating_sub(root.width()),
            ),
        );
        line.push_span(root);
        Some(line)
    }

    fn panes(area: Rect) -> [Rect; 3] {
        Layout::vertical([
            Constraint::Min(0),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(area)
    }

    pub(super) fn render_progress(&self, f: &mut Frame, done: usize, total: usize) {
        let [rows, bar, input] = Self::panes(f.area());
        self.rows(f, rows);
        let percent = done
            .saturating_mul(100)
            .checked_div(total)
            .unwrap_or_default();
        let label = format!("APPLYING {done}/{total}  {percent:>3}% ");
        let width = usize::from(bar.width).saturating_sub(label.len());
        let filled = done
            .saturating_mul(width)
            .checked_div(total)
            .unwrap_or_default();
        let line = Line::from(vec![
            Span::raw(label),
            Span::raw("█".repeat(filled)),
            Span::raw("─".repeat(width.saturating_sub(filled))),
        ]);
        f.render_widget(line, bar);
        draw_input(f, input, &self.editor, false);
    }

    pub(super) fn render(&mut self, f: &mut Frame) {
        let [rows, bar, input] = Self::panes(f.area());
        self.rows(f, rows);
        let status = self.status(usize::from(bar.width));
        self.visible = rows.height > 0 && status.is_some();
        if self.visible {
            f.render_widget(status.unwrap_or_default(), bar);
        } else {
            f.render_widget("Resize to review", bar);
        }
        draw_input(
            f,
            input,
            &self.editor,
            self.panel.is_none()
                && self.help.is_none()
                && self.filename.is_none()
                && self.dialog.is_none(),
        );
        if let Some(help) = &mut self.help {
            help.draw(f);
            return;
        }
        if let Some(dialog) = &self.dialog {
            self.dialog(f, rows, dialog);
            return;
        }
        if self.filename_active()
            && let Some(panel) = &mut self.filename
        {
            panel.draw(f);
            return;
        }
        if let Some(panel) = &mut self.panel {
            panel.draw(f, rows);
        }
    }
}

// Wrap on cell boundaries without splitting wide graphemes.
pub(super) fn wrap_line(value: String, width: usize) -> Vec<Line<'static>> {
    let span = Span::raw(value);
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut used = 0usize;
    for g in span.styled_graphemes(Style::default()) {
        let cells = g.symbol.width();
        if used > 0 && used.saturating_add(cells) > width {
            lines.push(Line::from(std::mem::take(&mut line)));
            used = 0;
        }
        line.push_str(g.symbol);
        used = used.saturating_add(cells);
    }
    lines.push(Line::from(line));
    lines
}

fn padded(mut text: String, width: usize) -> String {
    text.push_str(&" ".repeat(width.saturating_sub(text.width())));
    text
}

pub(super) fn draw_input(f: &mut Frame, area: Rect, e: &Editor, focused: bool) {
    let col = u16::try_from(e.prefix().width())
        .unwrap_or(u16::MAX)
        .saturating_add(2);
    let offset = col.saturating_sub(area.width.saturating_sub(1));
    f.render_widget(
        Paragraph::new(format!("› {}", e.text.replace(char::is_control, "�"))).scroll((0, offset)),
        area,
    );
    if focused && area.width > 0 && area.height > 0 {
        f.set_cursor_position((area.x.saturating_add(col.saturating_sub(offset)), area.y));
    }
}
