use super::{DEPTHS, Editor, Field, LEVELS, MODES, Panel, SORTS};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph},
};
use unicode_width::UnicodeWidthStr;

fn region(area: Rect, x: u16, y: u16, w: u16, h: u16) -> Rect {
    Rect::new(area.x.saturating_add(x), area.y.saturating_add(y), w, h).intersection(area)
}

fn style(enabled: bool, focus: bool) -> Style {
    match (enabled, focus) {
        (false, _) => Style::new().dim(),
        (true, true) => Style::new().reversed(),
        _ => Style::new(),
    }
}

impl Panel {
    pub(in crate::ocd::mrn::tui) fn draw(&mut self, f: &mut Frame, rows: Rect) {
        let screen = if rows.height >= 22 { rows } else { f.area() };
        self.fits = screen.width >= 78 && screen.height >= 22;
        if !self.fits {
            f.render_widget(Clear, screen);
            f.render_widget("Resize to edit options (78 x 22)", screen);
            return;
        }
        let area = region(
            screen,
            screen.width.saturating_sub(78) / 2,
            screen.height.saturating_sub(22) / 2,
            78,
            22,
        );
        if let Some(browser) = &mut self.browser {
            browser.draw(f, area);
            return;
        }
        f.render_widget(Clear, area);
        f.render_widget(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .title(Line::from(" Options ").centered().bold()),
            area,
        );
        let directory = super::super::view::fit(
            &self
                .draft
                .traversal
                .dir
                .to_string_lossy()
                .replace(char::is_control, "?"),
            61,
        );
        f.render_widget(
            Span::styled(
                format!("Directory    {directory}"),
                style(true, self.focus == Field::Directory),
            ),
            region(area, 2, 1, 74, 1),
        );
        for (row, field, label, editor) in [
            (2, Field::Filter, "Filter", &self.filter),
            (3, Field::Extensions, "Extensions", &self.extensions),
        ] {
            f.render_widget(
                Span::styled(label, style(self.enabled(field), self.focus == field)),
                region(area, 2, row, 12, 1),
            );
            self.input_box(f, region(area, 15, row, 61, 1), field, editor);
        }
        self.groups(f, area);
        if let Some(error) = &self.error {
            f.render_widget(
                Line::from(vec![Span::raw("ERROR  ").red(), Span::raw(error.as_str())]),
                region(area, 2, 19, 74, 1),
            );
        }
        for (x, field, label) in [
            (26, Field::Ok, "    OK    "),
            (42, Field::Reset, "  RESET   "),
        ] {
            f.render_widget(
                Span::styled(label, style(true, self.focus == field)),
                region(area, x, 20, 10, 1),
            );
        }
    }

    fn input_box(&self, f: &mut Frame, area: Rect, field: Field, editor: &Editor) {
        let active = self.focus == field;
        let enabled = self.enabled(field);
        let cursor = u16::try_from(editor.prefix().width()).unwrap_or(u16::MAX);
        let offset = if active {
            cursor.saturating_sub(area.width.saturating_sub(1))
        } else {
            0
        };
        f.render_widget(
            Paragraph::new(editor.text.replace(char::is_control, "?"))
                .style(style(enabled, false))
                .scroll((0, offset)),
            area,
        );
        if active {
            f.set_cursor_position((area.x.saturating_add(cursor.saturating_sub(offset)), area.y));
        }
    }

    fn groups(&self, f: &mut Frame, area: Rect) {
        let c = &self.draft;
        let traversal = region(area, 25, 4, 28, 6);
        self.group(
            f,
            region(area, 2, 4, 23, 6),
            Field::Selection,
            "SELECTION",
            &["Files", "Directories", "All"],
            &MODES.map(|v| v == c.mode),
        );
        self.group(
            f,
            traversal,
            Field::Traversal,
            "TRAVERSAL",
            &["Current directory", "Recursive", "Depth"],
            &DEPTHS.map(|v| v == self.traversal),
        );
        self.input_box(
            f,
            region(traversal, 13, 4, 12, 1),
            Field::Depth,
            &self.depth,
        );
        self.group(
            f,
            region(area, 53, 4, 23, 6),
            Field::Execution,
            "EXECUTION",
            &["Dry run", "Git", "Undo script"],
            &[c.execution.dry_run, c.execution.git, c.execution.undo],
        );
        self.group(
            f,
            region(area, 2, 10, 23, 9),
            Field::Sort,
            "SORT",
            &["Extension", "Name", "Path", "Size", "Created", "Modified"],
            &SORTS.map(|v| v == c.ordering.sort),
        );
        self.group(
            f,
            region(area, 25, 10, 28, 9),
            Field::Ordering,
            "ORDERING",
            &[
                "Reverse",
                "Directories first",
                "Natural sorting",
                "Case sensitive",
            ],
            &[
                c.ordering.reverse,
                !c.ordering.mix_dirs,
                !c.ordering.lexical,
                c.ordering.case_sensitive,
            ],
        );
        self.group(
            f,
            region(area, 53, 10, 23, 9),
            Field::Output,
            "OUTPUT",
            &["Silent", "Normal", "Summary", "Detailed", "Debug"],
            &LEVELS.map(|v| v == c.output.verbosity()),
        );
    }

    fn group<const N: usize>(
        &self,
        f: &mut Frame,
        area: Rect,
        field: Field,
        title: &str,
        labels: &[&str; N],
        values: &[bool; N],
    ) {
        let active =
            self.focus == field || (field == Field::Traversal && self.focus == Field::Depth);
        if active {
            f.render_widget(Block::bordered().border_type(BorderType::Rounded), area);
        }
        let enabled = self.enabled(field);
        let heading = style(enabled, false).bold();
        let accelerator = super::ACCELERATORS
            .iter()
            .find(|(group, _)| *group == field)
            .map(|(_, key)| *key);
        let mut highlighted = false;
        let spans = title
            .chars()
            .map(|c| {
                let highlight = !highlighted && Some(c.to_ascii_lowercase()) == accelerator;
                highlighted |= highlight;
                Span::styled(
                    c.to_string(),
                    if highlight { heading.red() } else { heading },
                )
            })
            .collect::<Vec<_>>();
        f.render_widget(
            Line::from(spans),
            region(area, 2, 1, area.width.saturating_sub(4), 1),
        );
        let checkbox = matches!(field, Field::Ordering | Field::Execution);
        for ((label, checked), row) in labels.iter().zip(values).zip(0u16..) {
            let marker = match (checkbox, checked) {
                (true, true) => "[x]",
                (true, false) => "[ ]",
                (false, true) => "(*)",
                (false, false) => "( )",
            };
            let focused = self.focus == field
                && if checkbox {
                    self.check_row == usize::from(row)
                } else {
                    *checked
                };
            f.render_widget(
                Span::styled(format!("{marker} {label}"), style(enabled, focused)),
                region(
                    area,
                    2,
                    row.saturating_add(2),
                    area.width.saturating_sub(4),
                    1,
                ),
            );
        }
    }
}
