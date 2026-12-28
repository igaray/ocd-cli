//! Single-line rule excerpts. Keep the pointer and source in the same viewport.
use super::Problem;
use crate::ocd::mrn::diagnostics::Diagnostic;
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::Style,
    text::Span,
    widgets::{Paragraph, Wrap},
};
use std::fmt::Write;
use unicode_width::UnicodeWidthStr;

impl Problem {
    pub(super) fn draw(&self, frame: &mut Frame, area: Rect, input: &str) {
        let (body, text) = match self {
            Self::Message(text) => (area, text.clone()),
            Self::Rules(d) => rule(frame, area, input, d),
        };
        let text = text.replace(|c: char| c.is_control() && c != '\n', "�");
        frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }), body);
    }
}

fn rule(frame: &mut Frame, area: Rect, input: &str, d: &Diagnostic) -> (Rect, String) {
    let width = usize::from(area.width);
    if width < 5 || area.height < 5 {
        return (area, format!("{}\n{}", d.message, d.label));
    }
    let (source, column, marked) = excerpt(input, d, width);
    let pointer = if marked == 0 {
        "│".to_owned()
    } else {
        format!("┬{}", "─".repeat(marked.saturating_sub(1)))
    };
    let mut guide = format!("{}{}", " ".repeat(column), pointer);
    // Route a long annotation back to the left instead of wrapping the elbow.
    let indent = if column > 0 && column.saturating_add(3).saturating_add(d.label.width()) > width {
        let _ = write!(guide, "\n╭{}╯", "─".repeat(column.saturating_sub(1)));
        0
    } else {
        column
    };
    let rows = if indent == column { 3 } else { 4 };
    let [header, body] =
        Layout::vertical([Constraint::Length(rows), Constraint::Min(1)]).areas(area);
    let heading = d.message.replace(char::is_control, "�");
    frame.render_widget(
        Paragraph::new(format!("{heading}\n{source}\n{guide}")),
        header,
    );
    let mut label = format!("{}╰─ {}", " ".repeat(indent), d.label);
    if let Some(help) = &d.help {
        label.push_str("\nHelp: ");
        label.push_str(help);
    }
    (body, label)
}

// Map byte spans to terminal cells without slicing through a grapheme.
// Leave one cell at EOF even if the program exactly fills the dialog.
fn excerpt(input: &str, d: &Diagnostic, width: usize) -> (String, usize, usize) {
    let before = input
        .get(..d.span.start)
        .unwrap_or_default()
        .replace(char::is_control, "�");
    let after = input
        .get(d.span.start..)
        .unwrap_or_default()
        .replace(char::is_control, "�");
    let target = after.width().max(1).min(width / 2);
    let room = width.saturating_sub(target);
    let left = suffix(before, room);
    let column = left.width();
    let available = width.saturating_sub(column);
    let clipped = after.width() > available;
    let limit = available.saturating_sub(usize::from(clipped));
    let mut source = left;
    let mut used = 0usize;
    let mut marked = 0usize;
    let mut offset = d.span.start;
    for g in Span::raw(after).styled_graphemes(Style::default()) {
        used = used.saturating_add(g.symbol.width());
        if used > limit {
            break;
        }
        source.push_str(g.symbol);
        if offset < d.span.end {
            marked = used;
        }
        offset = offset.saturating_add(g.symbol.len());
    }
    if clipped {
        source.push('…');
    }
    (source, column, marked)
}

// Start at a grapheme boundary even when the omitted prefix contains wide text.
fn suffix(text: String, room: usize) -> String {
    if text.width() <= room {
        return text;
    }
    let mut skip = text.width().saturating_sub(room).saturating_add(1);
    let mut result = String::from("…");
    for g in Span::raw(text).styled_graphemes(Style::default()) {
        if skip > 0 {
            skip = skip.saturating_sub(g.symbol.width());
        } else {
            result.push_str(g.symbol);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::excerpt;
    use crate::ocd::mrn::parse_program;
    use unicode_width::UnicodeWidthStr;

    #[test]
    fn eof_stays_inside_the_dialog_at_every_width() {
        let input = format!("i 0 '{}',r", "界e\u{301}".repeat(40));
        let error = parse_program(&input).unwrap_err();
        for width in 12..100 {
            let (line, column, marked) = excerpt(&input, &error, width);
            assert!(line.starts_with('…'));
            assert!(line.ends_with(",r"));
            assert_eq!(column, line.width());
            assert!(column < width);
            assert_eq!(marked, 0);
        }
    }

    #[test]
    fn middle_error_keeps_context_on_both_sides() {
        let input = format!("{}bad,{}", "s l,".repeat(50), "s u,".repeat(50));
        let error = parse_program(&input).unwrap_err();
        let (line, column, marked) = excerpt(&input, &error, 32);
        assert!(line.starts_with('…') && line.ends_with('…'));
        assert!(line.width() <= 32);
        assert_eq!(line.split_once("bad").unwrap().0.width(), column);
        assert_eq!(marked, 3);
    }
}
