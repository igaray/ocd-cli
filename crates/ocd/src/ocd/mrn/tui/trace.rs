//! Only the current source's intermediate strings live in the dialog.
use super::super::{
    interpreter::Outcome,
    program::{Instruction, Program},
    root,
};
use super::{
    App,
    view::{padded, safe, wrap_line},
};
use ratatui::{
    style::{Style, Stylize},
    text::{Line, Span},
};
use unicode_width::UnicodeWidthStr;

#[derive(Default)]
pub(super) struct Table {
    selected: Option<usize>,
    rows: Vec<(String, Style)>,
    pub offset: usize,
}

impl App {
    fn trace_rows(&self) -> anyhow::Result<Vec<(String, Style)>> {
        let Some((program, inputs)) = self.preview.as_ref().and_then(|p| p.evidence.as_ref())
        else {
            return Ok(Vec::new());
        };
        let Some(source) = self.files().get(self.selected) else {
            return Ok(Vec::new());
        };
        let mut rows = vec![(self.name(source), Style::new())];
        let mut name = self.names.get(source).cloned();
        if let Some(edited) = &name {
            rows.push((
                self.name(&source.with_file_name(edited.file_name())),
                Style::new().green(),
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
        let mut previous = rows.last().map_or_else(String::new, |r| r.0.clone());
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
                Outcome::NoMatch => " (no match)",
                Outcome::NoDate => " (no date)",
                Outcome::Directory => " (directory)",
            };
            let value = if path.is_empty() { "(empty)" } else { &path };
            rows.push((format!("{value}{note}"), style));
        }
        for step in completed..program.spans.len() {
            rows.push(if inputs.failure == Some((step, self.selected)) {
                ("ERROR".to_owned(), Style::new().red())
            } else {
                (String::new(), Style::new())
            });
        }
        Ok(rows)
    }

    pub(super) fn append_trace(&mut self, lines: &mut Vec<Line<'static>>, width: usize) {
        let Some((program, _)) = self.preview.as_ref().and_then(|p| p.evidence.as_ref()) else {
            return;
        };
        if self.trace.selected != Some(self.selected) {
            let Ok(rows) = self.trace_rows() else {
                lines.push(Line::from("Trace unavailable"));
                return;
            };
            self.trace = Table {
                selected: Some(self.selected),
                rows,
                offset: 0,
            };
        }
        if self.trace.rows.is_empty() {
            return;
        }
        self.trace.draw(lines, width, program, &self.editor.text);
    }
}

impl Table {
    fn draw(
        &mut self,
        lines: &mut Vec<Line<'static>>,
        width: usize,
        program: &Program,
        text: &str,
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
            .map(|r| r.0.width())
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
        for (i, (path, style)) in self.rows.iter().enumerate() {
            let step = i.checked_sub(initial);
            let number = step.map_or_else(String::new, |n| n.saturating_add(1).to_string());
            let label = step
                .and_then(|n| program.spans.get(n))
                .and_then(|r| text.get(r.clone()))
                .unwrap_or(if i == 0 { "Original" } else { "Edited" });
            let mut parts = wrap_line(label.to_owned(), column).into_iter();
            let first = parts.next().unwrap_or_default().to_string();
            lines.push(Line::from(vec![
                Span::raw(format!("{number:>digits$}  {}  ", padded(first, column))),
                Span::styled(window(path, self.offset, room), *style),
            ]));
            for part in parts {
                lines.push(Line::from(format!(
                    "{}{}",
                    " ".repeat(digits.saturating_add(2)),
                    part
                )));
            }
        }
    }
}

fn window(path: &str, offset: usize, width: usize) -> String {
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
        }
    }
    result
}
