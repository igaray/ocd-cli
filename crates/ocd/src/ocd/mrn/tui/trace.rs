//! Only the current source's intermediate strings live in the dialog.
use super::super::{
    interpreter::Outcome,
    program::{Instruction, Program},
    root,
};
use super::{
    App, diff,
    view::{padded, safe, wrap_line},
};
use crate::ocd::date::DateSource;
use ratatui::{
    style::{Style, Stylize},
    text::{Line, Span},
};
use unicode_width::UnicodeWidthStr;

struct Row {
    label: String,
    path_len: Option<usize>,
    style: Style,
}
impl Row {
    fn path(mut path: String, style: Style, note: &str) -> Self {
        let len = path.len();
        if path.is_empty() {
            path.push_str("(empty)");
        }
        path.push_str(note);
        Self {
            label: path,
            path_len: Some(len),
            style,
        }
    }
    fn text(&self) -> Option<&str> {
        self.label.get(..self.path_len?)
    }
}

#[derive(Default)]
pub(super) struct Table {
    selected: Option<usize>,
    rows: Vec<Row>,
    target: Option<usize>,
    pub offset: usize,
    pub page: usize,
    cursor: Option<usize>,
    pub reveal: Option<usize>,
}

impl App {
    pub(super) fn trace_input(&mut self, event: super::Event) -> anyhow::Result<super::Action> {
        use super::{Action, Command, Scope};
        let page = self.trace.page.max(1);
        match Scope::Diagnostics.event(&event) {
            Command::PageBack => self.dialog_offset = self.dialog_offset.saturating_sub(page),
            Command::PageForward => self.dialog_offset = self.dialog_offset.saturating_add(page),
            Command::First => self.dialog_offset = 0,
            Command::Last => self.dialog_offset = usize::MAX,
            Command::ScrollLeft => {
                self.trace.offset = self.trace.offset.saturating_sub(1);
            }
            Command::ScrollRight => {
                self.trace.offset = self.trace.offset.saturating_add(1);
            }
            _ => match Scope::Listing.event(&event) {
                Command::Apply => {}
                Command::Previous
                | Command::Next
                | Command::PreviousConflict
                | Command::NextConflict
                | Command::PreviousChange
                | Command::NextChange => {
                    self.dialog_offset = 0;
                    return self.main_input(event);
                }
                _ => return self.main_input(event),
            },
        }
        Ok(Action::Stay)
    }

    fn trace_rows(&self) -> anyhow::Result<Vec<Row>> {
        let Some((program, inputs)) = self.preview.as_ref().and_then(|p| p.evidence.as_ref())
        else {
            return Ok(Vec::new());
        };
        let Some(source) = self.files().get(self.selected) else {
            return Ok(Vec::new());
        };
        let mut rows = vec![Row::path(self.name(source), Style::new(), "")];
        let mut name = self.names.get(source).cloned();
        if let Some(edited) = &name {
            rows.push(Row::path(
                self.name(&source.with_file_name(edited.file_name())),
                Style::new().green(),
                "",
            ));
        } else if program
            .instructions()
            .iter()
            .any(|i| !matches!(i, Instruction::DateSort(_)))
        {
            name = self
                .sources
                .as_ref()
                .and_then(|s| s.kind(self.selected))
                .map(|k| k.name(source))
                .transpose()?;
        }
        let steps = inputs.inspect(program, root(&self.config), self.selected, source, name)?;
        let mut previous = rows.last().map_or_else(String::new, |r| r.label.clone());
        let completed = steps.len();
        for step in steps {
            let path = safe(&step.path);
            let style = if path == previous {
                Style::new().dim()
            } else {
                Style::new().green()
            };
            previous.clone_from(&path);
            let note = match step.outcome {
                Outcome::Applied => "",
                Outcome::Date(DateSource::Path) => " (path)",
                Outcome::Date(DateSource::Exif) => " (EXIF)",
                Outcome::Date(DateSource::Filesystem) => " (filesystem)",
                Outcome::NoMatch => " (no match)",
                Outcome::NoDate => " (no date)",
                Outcome::Directory => " (directory)",
            };
            rows.push(Row::path(path, style, note));
        }
        for step in completed..program.spans.len() {
            rows.push(if inputs.failure == Some((step, self.selected)) {
                Row {
                    label: "ERROR".into(),
                    style: Style::new().red(),
                    path_len: None,
                }
            } else {
                Row {
                    label: String::new(),
                    style: Style::new(),
                    path_len: None,
                }
            });
        }
        Ok(rows)
    }

    pub(super) fn append_trace(&mut self, lines: &mut Vec<Line<'static>>, width: usize) {
        let Some((program, _)) = self.preview.as_ref().and_then(|p| p.evidence.as_ref()) else {
            return;
        };
        if let Some(source) = self.files().get(self.selected)
            && self.excluded.contains(super::source_key(source))
        {
            lines.push(Line::default());
            lines.extend(super::view::wrap_line(
                format!("Original    {}", self.name(source)),
                width,
            ));
            lines.push(Line::from("Status      Excluded").dim());
            return;
        }
        if self.trace.selected != Some(self.selected) {
            let Ok(rows) = self.trace_rows() else {
                lines.push(Line::from("Trace unavailable"));
                return;
            };
            self.transition.clear();
            self.trace = Table {
                selected: Some(self.selected),
                rows,
                offset: 0,
                ..Table::default()
            };
        }
        if self.trace.rows.is_empty() {
            return;
        }
        let cursor = self.editor.cursor;
        let active = program
            .spans
            .iter()
            .position(|span| cursor <= span.end)
            .or_else(|| program.spans.len().checked_sub(1));
        if self.listing.since.is_none() {
            self.trace
                .compare(active, program.spans.len(), &mut self.transition);
        }
        self.trace.draw(
            lines,
            width,
            program,
            &self.editor.text,
            active,
            self.transition.result.as_ref(),
        );
        if self.trace.cursor == Some(cursor) || self.diagnostic().is_some() {
            self.trace.reveal = None;
        }
        self.trace.cursor = Some(cursor);
    }
}

impl Table {
    fn compare(
        &mut self,
        active: Option<usize>,
        count: usize,
        work: &mut diff::Background<diff::Pair>,
    ) {
        let target = active.map(|n| self.rows.len().saturating_sub(count).saturating_add(n));
        if self.target == target {
            return;
        }
        self.target = target;
        work.clear();
        let Some(i) = target else {
            return;
        };
        let Some(before) = self.rows.get(i.saturating_sub(1)).and_then(Row::text) else {
            return;
        };
        let Some(after) = self.rows.get(i).and_then(Row::text) else {
            return;
        };
        if before != after {
            let old = before.to_owned();
            let new = after.to_owned();
            work.submit(move |_| diff::Pair::between(&old, &new));
        }
    }

    fn result(
        &self,
        i: usize,
        row: &Row,
        room: usize,
        pair: Option<&diff::Pair>,
    ) -> Vec<Span<'static>> {
        let path = &row.label;
        let (value, offset) = window(
            path,
            self.offset.min(path.width().saturating_sub(room)),
            room,
        );
        if let (Some(pair), Some(target)) = (pair, self.target) {
            if i == target {
                return pair.new.paint(
                    &value,
                    offset,
                    Style::new(),
                    Style::new().white().bg(diff::ADDED),
                );
            }
            if i.saturating_add(1) == target {
                return pair.old.paint(
                    &value,
                    offset,
                    Style::new(),
                    Style::new().white().bg(diff::REMOVED),
                );
            }
        }
        vec![Span::styled(value, row.style)]
    }

    fn draw(
        &mut self,
        lines: &mut Vec<Line<'static>>,
        width: usize,
        program: &Program,
        text: &str,
        active: Option<usize>,
        pair: Option<&diff::Pair>,
    ) {
        let digits = program.spans.len().to_string().len();
        let column = program
            .instruction_width
            .max(11)
            .min(width.saturating_sub(digits.saturating_add(16)));
        let room = width.saturating_sub(digits.saturating_add(column).saturating_add(4));
        let longest = self
            .rows
            .iter()
            .map(|r| r.label.width())
            .max()
            .unwrap_or_default();
        self.offset = self.offset.min(longest.saturating_sub(room));
        lines.push(Line::default());
        lines.push(
            Line::from(format!(
                "{:>digits$}  {:column$}  Result",
                "#", "Instruction"
            ))
            .bold(),
        );
        lines.push(Line::from("─".repeat(width)));
        let initial = self.rows.len().saturating_sub(program.spans.len());
        for (i, row) in self.rows.iter().enumerate() {
            let step = i.checked_sub(initial);
            let focused = step.is_some() && step == active;
            let emphasis = if focused {
                self.reveal = Some(lines.len());
                Style::new().reversed()
            } else {
                Style::new()
            };
            let number = step.map_or_else(String::new, |n| n.saturating_add(1).to_string());
            let label = step
                .and_then(|n| program.spans.get(n))
                .and_then(|r| text.get(r.clone()))
                .unwrap_or(if i == 0 { "Original" } else { "Edited" });
            let mut parts = wrap_line(label.to_owned(), column).into_iter();
            let first = parts.next().unwrap_or_default().to_string();
            let mut spans = vec![Span::styled(
                format!("{number:>digits$}  {}  ", padded(first, column)),
                emphasis,
            )];
            spans.extend(self.result(i, row, room, pair));
            lines.push(Line::from(spans));
            for part in parts {
                lines.push(
                    Line::from(format!("{}{}", " ".repeat(digits.saturating_add(2)), part))
                        .style(emphasis),
                );
            }
        }
    }
}

fn window(path: &str, offset: usize, width: usize) -> (String, usize) {
    let mut skipped = 0usize;
    let span = Span::raw(path);
    let mut used = 0usize;
    let mut result = String::new();
    for g in span.styled_graphemes(Style::default()) {
        let start = used;
        used = used.saturating_add(g.symbol.width());
        if used > offset.saturating_add(width) {
            break;
        }
        if start >= offset {
            result.push_str(g.symbol);
        } else {
            skipped = skipped.saturating_add(g.symbol.len());
        }
    }
    (result, skipped)
}
