use super::{App, Dialog, diff, editor::Editor, layout};
use crate::ocd::options::Mode;
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph},
};
use std::path::{Path, PathBuf};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

pub(super) fn relative(root: &Path, path: &Path) -> String {
    safe(
        &path
            .strip_prefix(root)
            .unwrap_or(path)
            .display()
            .to_string(),
    )
}

fn listing_text(
    full: &str,
    width: usize,
    base: Style,
    marks: Option<(&diff::Marks, ratatui::style::Color)>,
) -> Vec<Span<'static>> {
    let clipped = fit(full, width);
    let Some((marks, color)) = marks else {
        return vec![Span::styled(padded(clipped, width), base)];
    };
    let mut spans = Vec::new();
    let visible = if full.width() > width {
        spans.push(Span::styled("…", base));
        clipped.strip_prefix('…').unwrap_or_default()
    } else {
        &clipped
    };
    spans.extend(marks.paint(
        visible,
        full.len().saturating_sub(visible.len()),
        base,
        color,
    ));
    spans.push(Span::styled(
        " ".repeat(width.saturating_sub(clipped.width())),
        base,
    ));
    spans
}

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
    for (i, c) in s.grapheme_indices(true).rev() {
        let Some(next) = room.checked_sub(c.width()) else {
            break;
        };
        room = next;
        start = i;
    }
    format!("…{}", s.get(start..).unwrap_or_default())
}

pub(super) fn safe(s: &str) -> String {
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

fn listing_frame(f: &mut Frame, area: Rect) -> (Rect, Rect) {
    let frame = Block::bordered().border_type(BorderType::Rounded);
    let inner = frame.inner(area);
    f.render_widget(frame, area);
    let [left, right] = Layout::horizontal([Constraint::Percentage(50); 2]).areas(inner);
    if !right.is_empty() {
        for (y, junction) in [(area.y, "┬"), (area.bottom().saturating_sub(1), "┴")] {
            f.render_widget(junction, Rect::new(right.x, y, 1, 1));
        }
    }
    (left, right)
}

impl App {
    pub(super) fn files(&self) -> &[PathBuf] {
        self.sources.as_ref().map_or(&[], |s| s.files.as_slice())
    }

    pub(super) fn name(&self, path: &Path) -> String {
        relative(super::super::root(&self.config), path)
    }

    pub(super) fn display_plan(&self) -> Option<&super::Plan> {
        self.preview
            .as_ref()
            .filter(|p| p.error.is_none())
            .and_then(|p| p.plan.as_ref())
            .or(self.last_good.as_ref())
    }
    pub(super) fn pair(&self, path: &Path) -> (String, String, bool) {
        let change = self.display_plan().and_then(|p| p.changes.get(path));
        let original = self.name(path);
        let target = change.map_or_else(|| original.clone(), |c| self.name(&c.destination));
        (original, target, change.is_some())
    }

    fn listing_counts(&self, f: &mut Frame, left: Rect) {
        let total = self.files().len();
        let current = self.selected.saturating_add(1).min(total);
        let position = format!(" {current}/{total} ");
        let width = u16::try_from(position.len()).unwrap_or(u16::MAX);
        if width < left.width {
            f.render_widget(
                position,
                Rect::new(
                    left.right().saturating_sub(width.saturating_add(1)),
                    left.bottom(),
                    width,
                    1,
                ),
            );
        }
        if !self.excluded.is_empty() {
            let count = format!(" ⊘ {} ", self.excluded.len());
            let available = left.width.saturating_sub(width.saturating_add(3));
            f.render_widget(
                count,
                Rect::new(left.x.saturating_add(1), left.bottom(), available, 1),
            );
        }
    }
    fn rows(&self, f: &mut Frame, area: Rect) {
        let (left, right) = listing_frame(f, area);
        self.listing_counts(f, left);
        let height = usize::from(left.height);
        let start = self.first;
        let width = self.files().len().to_string().len();
        let mut originals = Vec::new();
        let mut finals = Vec::new();
        for (i, path) in self.files().iter().enumerate().skip(start).take(height) {
            let (a, b, changed) = self.pair(path);
            let marks = self
                .preview
                .as_ref()
                .filter(|p| p.error.is_none())
                .and_then(|p| p.plan.as_ref())
                .and_then(|plan| plan.changes.get_index_of(path))
                .and_then(|index| self.listing.work.result.as_ref()?.get(index));
            let base = if i == self.selected {
                Style::new().white().on_black()
            } else {
                Style::new()
            };
            let excluded = self.excluded.contains(super::source_key(path));
            let base = if excluded { base.dim() } else { base };
            let result = if changed { base.green() } else { base };
            let conflict = self.conflict(path).is_some();
            let marker = if conflict {
                "⊗"
            } else if excluded {
                "⊘"
            } else if changed {
                "●"
            } else {
                "○"
            };
            let mut lhs = vec![Span::styled(
                format!(" {:>width$} ", i.saturating_add(1)),
                base,
            )];
            lhs.extend(listing_text(
                &a,
                usize::from(left.width).saturating_sub(width.saturating_add(2)),
                base,
                marks.map(|m| (&m.old, diff::REMOVED)),
            ));
            originals.push(Line::from(lhs));
            let mut rhs = vec![
                Span::raw("│"),
                Span::styled(marker, if conflict { base.red() } else { result }),
                Span::styled(" ", base),
            ];
            rhs.extend(listing_text(
                &b,
                usize::from(right.width).saturating_sub(3),
                if marks.is_some() { base } else { result },
                marks.map(|m| (&m.new, diff::ADDED)),
            ));
            finals.push(Line::from(rhs));
        }
        finals.resize_with(height, || Line::from("│"));
        f.render_widget(Paragraph::new(originals), left);
        f.render_widget(Paragraph::new(finals), right);
    }

    fn dialog(&mut self, f: &mut Frame, dialog: Dialog) {
        let width = usize::from(layout::full(f.area()).width.saturating_sub(2));
        let (title, lines) = match dialog {
            Dialog::Details => ("Details".to_owned(), self.details(width)),
            Dialog::Diagnostic => {
                let message = if let Some(problem) = self
                    .files()
                    .get(self.selected)
                    .and_then(|p| self.conflict(p))
                {
                    format!("Conflict: {}", safe(problem))
                } else if let Some(problem) = self.diagnostic() {
                    problem.description(&self.editor.text, width)
                } else if self.preview.is_some() {
                    "valid program".to_owned()
                } else {
                    "checking program".to_owned()
                };
                let mut lines: Vec<_> = message
                    .split('\n')
                    .flat_map(|line| wrap_line(line.to_owned(), width))
                    .collect();
                self.append_trace(&mut lines, width);
                let title = if self.files().is_empty() {
                    "Diagnostics".to_owned()
                } else {
                    format!(
                        "Diagnostics · {}/{}",
                        self.selected.saturating_add(1),
                        self.files().len()
                    )
                };
                (title, lines)
            }
        };
        let area = layout::content(f.area(), lines.len());
        let block = panel_block(&title);
        f.render_widget(Clear, area);
        let limit = lines
            .len()
            .saturating_sub(usize::from(area.height.saturating_sub(2)));
        let page = usize::from(area.height.saturating_sub(2));
        self.trace.page = page;
        if let Some(row) = self.trace.reveal.take() {
            self.dialog_offset = self
                .dialog_offset
                .min(if row < page { 0 } else { row })
                .max(row.saturating_add(1).saturating_sub(page));
        }
        let offset = self.dialog_offset.min(limit);
        self.dialog_offset = offset;
        f.render_widget(
            Paragraph::new(
                lines
                    .into_iter()
                    .skip(offset)
                    .take(page)
                    .collect::<Vec<_>>(),
            )
            .block(block),
            area,
        );
        if limit > 0 && matches!(dialog, Dialog::Diagnostic) {
            use ratatui::widgets::{Scrollbar, ScrollbarOrientation, ScrollbarState};
            let mut state = ScrollbarState::new(limit.saturating_add(page))
                .viewport_content_length(page)
                .position(offset);
            let track = Rect {
                y: area.y.saturating_add(1),
                height: area.height.saturating_sub(2),
                ..area
            };
            f.render_stateful_widget(
                Scrollbar::new(ScrollbarOrientation::VerticalRight),
                track,
                &mut state,
            );
        }
    }

    fn details(&self, width: usize) -> Vec<Line<'static>> {
        let Some(path) = self.files().get(self.selected) else {
            return Vec::new();
        };
        let (original, result, _) = self.pair(path);
        let label = self.last_good.as_ref().map_or("Final", |_| "Last valid");
        let mut lines = Vec::new();
        let mut details = vec![("Original", original)];
        if self.excluded.contains(super::source_key(path)) {
            details.push(("Status", "Excluded".to_owned()));
        } else if let Some(name) = self.names.get(path) {
            details.push(("Edited", safe(&name.file_name())));
        }
        if let Some(conflict) = self.conflict(path) {
            if let Some(change) = self
                .preview
                .as_ref()
                .and_then(|p| p.plan.as_ref())
                .and_then(|plan| plan.changes.get(path))
            {
                details.push(("Proposed", self.name(&change.destination)));
            }
            details.push(("Conflict", safe(conflict)));
        } else {
            details.push((label, result));
        }
        for (title, value) in details {
            let mut label = title;
            for mut line in wrap_line(value, width.saturating_sub(12)) {
                line.spans.insert(0, Span::raw(format!("{label:<12}")));
                lines.push(line);
                label = "";
            }
        }
        lines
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

    fn flags(c: &super::MassRenameArgs) -> String {
        format!(
            "{} {} {}",
            if c.execution.git { "GIT" } else { "   " },
            if c.execution.undo { "UNDO" } else { "    " },
            if c.execution.dry_run { "DRY" } else { "   " }
        )
    }

    pub(super) fn status(&self, width: usize) -> Option<Line<'static>> {
        let c = &self.config;
        let mode = match c.mode {
            Mode::Files => "FILE",
            Mode::Directories => "DIR",
            Mode::All => "ALL",
        };
        let flags = Self::flags(c);
        let (state, changes) = self.evaluation();
        // Only the filter and root share spare columns. An edit must never
        // move any field, including when the count or state disappears.
        let gap = if width < 92 { "" } else { " " };
        let mode = format!(" {mode:<4} ");
        let sort = if width >= 80 { "SORT:" } else { "" };
        let options = format!("{flags} {sort}{gap}{:<8}", c.ordering.label());
        let count_width = self
            .files()
            .len()
            .to_string()
            .len()
            .max(4)
            .saturating_add(9);
        let state_width = 9_usize;
        let reserved = mode
            .width()
            .saturating_add(options.width())
            .saturating_add(state_width)
            .saturating_add(count_width);
        let spare = width.checked_sub(reserved)?;
        if spare < 4 {
            return None;
        }
        let filter_width = spare
            .saturating_sub(if (80..92).contains(&width) { 3 } else { 7 })
            .min(18);
        let filter = match &c.glob {
            Some(glob) if filter_width >= 10 => format!(
                "FILTER:{gap}{}",
                fit(
                    &safe(glob),
                    filter_width.saturating_sub(8).saturating_sub(gap.len())
                )
            ),
            Some(glob) => fit(&safe(glob), filter_width.saturating_sub(1)),
            None => String::new(),
        };
        let root_width = spare.saturating_sub(filter_width).saturating_sub(1);
        let root = fit(&safe(&c.traversal.dir.display().to_string()), root_width);
        let mut line = Line::default();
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
        let screen = f.area();
        self.visible = layout::supported(screen);
        if !self.visible {
            f.render_widget(
                Paragraph::new(format!(
                    "Terminal too small: {}×{}. Minimum: 72×20.",
                    screen.width, screen.height
                ))
                .wrap(ratatui::widgets::Wrap { trim: true }),
                screen,
            );
            return;
        }
        let [rows, bar, input] = Self::panes(screen);
        self.page = usize::from(rows.height.saturating_sub(2)).max(1);
        self.first = self
            .first
            .min(self.selected)
            .min(self.files().len().saturating_sub(self.page))
            .max(self.selected.saturating_add(1).saturating_sub(self.page));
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
            self.help.is_some()
                || matches!(self.dialog, Some(Dialog::Diagnostic))
                || (self.panel.is_none() && self.filename.is_none() && self.dialog.is_none()),
        );
        if let Some(help) = &mut self.help {
            help.draw(f);
            return;
        }
        if let Some(dialog) = self.dialog {
            self.dialog(f, dialog);
            return;
        }
        if self.filename_active()
            && let Some(panel) = &self.filename
        {
            panel.draw(f, &self.excluded);
            return;
        }
        if let Some(panel) = &mut self.panel {
            panel.draw(f);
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

pub(super) fn padded(mut text: String, width: usize) -> String {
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
