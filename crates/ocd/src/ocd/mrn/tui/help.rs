//! Read-only, modal MRN language reference.
use super::{Event, KeyCode, view::wrap_line};
use ratatui::{
    Frame,
    layout::Rect,
    style::Stylize,
    text::Line,
    widgets::{Block, BorderType, Clear, Paragraph},
};

const REFERENCE: &str = include_str!("help.txt");

#[derive(Default)]
pub(super) struct Help {
    offset: usize,
    height: usize,
    limit: usize,
}

pub(super) fn handle(panel: &mut Option<Help>, event: &Event) -> bool {
    if let Some(help) = panel {
        if !help.handle(event) {
            *panel = None;
        }
        return true;
    }
    if matches!(event, Event::Key(key) if key.code == KeyCode::F(1)) {
        *panel = Some(Help::default());
        return true;
    }
    false
}

impl Help {
    fn handle(&mut self, event: &Event) -> bool {
        let Event::Key(key) = event else { return true };
        let page = self.height.saturating_sub(1).max(1);
        self.offset = match key.code {
            KeyCode::Esc | KeyCode::F(1) => return false,
            KeyCode::Up => self.offset.saturating_sub(1),
            KeyCode::Down => self.offset.saturating_add(1),
            KeyCode::PageUp => self.offset.saturating_sub(page),
            KeyCode::PageDown | KeyCode::Char(' ') => self.offset.saturating_add(page),
            KeyCode::Home => 0,
            KeyCode::End => self.limit,
            _ => self.offset,
        }
        .min(self.limit);
        true
    }

    pub fn draw(&mut self, f: &mut Frame) {
        let screen = f.area();
        let width = screen.width.min(80);
        let height = screen.height.min(36);
        let area = Rect::new(
            screen.width.saturating_sub(width) / 2,
            screen.height.saturating_sub(height) / 2,
            width,
            height,
        );
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .title(Line::from(" MRN Help ").centered().bold())
            .title_bottom(Line::from(" Up/Down  PgUp/PgDn  Home/End  Esc close ").centered());
        let inner = block.inner(area);
        f.render_widget(Clear, area);
        f.render_widget(block, area);
        if inner.is_empty() {
            return;
        }
        let mut lines = Vec::new();
        for text in REFERENCE.lines() {
            let heading =
                !text.is_empty() && text.chars().all(|c| c.is_ascii_uppercase() || c == ' ');
            let parts = wrap_line(text.to_owned(), usize::from(inner.width));
            lines.extend(
                parts
                    .into_iter()
                    .map(|line| if heading { line.bold() } else { line }),
            );
        }
        self.height = usize::from(inner.height);
        self.limit = lines.len().saturating_sub(self.height);
        self.offset = self.offset.min(self.limit);
        let visible = lines
            .into_iter()
            .skip(self.offset)
            .take(self.height)
            .collect::<Vec<_>>();
        f.render_widget(Paragraph::new(visible), inner);
    }
}
