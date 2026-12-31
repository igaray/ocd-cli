//! Fixed-width reference. Only scroll keys belong to Help, not the program.
use super::{Command, KeyEvent, Scope, layout, view::panel_block};
use ratatui::{
    Frame,
    layout::Rect,
    style::Stylize,
    text::Line,
    widgets::{Clear, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState},
};

const REFERENCE: &str = include_str!("help.txt");

#[derive(Default)]
pub(super) struct Help {
    offset: usize,
    height: usize,
}

impl Help {
    pub(super) fn scroll(&mut self, key: KeyEvent) -> bool {
        let page = self.height.saturating_sub(1).max(1);
        self.offset = match Scope::Help.resolve(key) {
            Command::Previous => self.offset.saturating_sub(1),
            Command::Next => self.offset.saturating_add(1),
            Command::PageBack => self.offset.saturating_sub(page),
            Command::PageForward => self.offset.saturating_add(page),
            Command::First => 0,
            Command::Last => usize::MAX,
            _ => return false,
        };
        true
    }

    pub fn draw(&mut self, f: &mut Frame) {
        let area = layout::full(f.area());
        let block = panel_block("MRN Help")
            .title_bottom(Line::from(" ↑↓  PgUp/PgDn  Ctrl-Home/End  Esc close ").centered());
        let inner = block.inner(area);
        f.render_widget(Clear, area);
        f.render_widget(block, area);
        let text = layout::help_text(inner);
        self.height = usize::from(inner.height);
        let total = REFERENCE.lines().count();
        self.offset = self.offset.min(total.saturating_sub(self.height));
        let lines = REFERENCE
            .lines()
            .skip(self.offset)
            .take(self.height)
            .map(|s| {
                let line = Line::from(s);
                if !s.is_empty() && s.chars().all(|c| c.is_ascii_uppercase() || c == ' ') {
                    line.bold()
                } else {
                    line
                }
            })
            .collect::<Vec<_>>();
        f.render_widget(Paragraph::new(lines), text);
        if total > self.height {
            let mut state = ScrollbarState::new(total)
                .viewport_content_length(self.height)
                .position(self.offset);
            let track = Rect {
                y: inner.y,
                height: inner.height,
                ..area
            };
            f.render_stateful_widget(
                Scrollbar::new(ScrollbarOrientation::VerticalRight),
                track,
                &mut state,
            );
        }
    }
}

#[test]
fn reference_fits_inside_the_minimum_screen_without_reflow() {
    use unicode_width::UnicodeWidthStr;
    for line in REFERENCE.lines() {
        assert!(line.width() <= 68, "{line}");
    }
}
