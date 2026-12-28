use super::{Filename, Focus, draw_input};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear},
};
use unicode_width::UnicodeWidthStr;

fn border(title: &'static str, active: bool) -> Block<'static> {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .title(Line::from(title).centered());
    if active {
        block
            .border_style(Style::new().bold())
            .title_style(Style::new().bold())
    } else {
        block
    }
}

impl Filename {
    pub(in crate::ocd::mrn::tui) fn draw(&mut self, f: &mut Frame) {
        let screen = f.area();
        self.visible = screen.width >= 24 && screen.height >= 11;
        if !self.visible {
            f.render_widget(Clear, screen);
            f.render_widget("Resize to edit filename", screen);
            return;
        }
        let width = screen.width.min(78);
        let area = Rect::new(
            screen.width.saturating_sub(width) / 2,
            screen.height.saturating_sub(11) / 2,
            width,
            11,
        );
        f.render_widget(Clear, area);
        let [name, reorder, error, ok] =
            Layout::vertical([3, 6, 1, 1].map(Constraint::Length)).areas(area);
        let active = self.focus == Focus::Filename;
        let block = border(" Edit filename ", active);
        draw_input(f, block.inner(name), &self.editor, active);
        f.render_widget(block, name);
        let block = border(" Reorder ", !active);
        let [tokens, _, indexes] =
            Layout::vertical([2, 1, 1].map(Constraint::Length)).areas(block.inner(reorder));
        f.render_widget(block, reorder);
        self.tokens(f, tokens);
        draw_input(
            f,
            indexes,
            &self.reorder.indexes,
            self.focus == Focus::Indexes,
        );
        if let Some(message) = &self.error {
            f.render_widget(
                Line::from(vec![Span::raw("ERROR ").red(), Span::raw(message)]),
                error,
            );
        }
        f.render_widget(Line::from("OK").centered().bold(), ok);
    }

    // Show as many complete buttons as possible around the focused occurrence.
    fn tokens(&self, f: &mut Frame, area: Rect) {
        let r = &self.reorder;
        let width = usize::from(area.width);
        let mut start = r.selected;
        let mut used = 0usize;
        for (i, &id) in r
            .order
            .iter()
            .enumerate()
            .take(r.selected.saturating_add(1))
            .rev()
        {
            let Some(token) = r.tokens.get(id) else {
                break;
            };
            used = used.saturating_add(button_width(token, id));
            if used > width {
                break;
            }
            start = i;
        }
        let mut x = area.x;
        for (i, &id) in r.order.iter().enumerate().skip(start) {
            let Some(token) = r.tokens.get(id) else {
                break;
            };
            let w = u16::try_from(button_width(token, id))
                .unwrap_or(u16::MAX)
                .min(area.width);
            if x.saturating_add(w) > area.right() {
                break;
            }
            let style = if self.focus == Focus::Tokens && i == r.selected {
                Style::new().reversed()
            } else {
                Style::new()
            };
            let label = token.replace(' ', "␠").replace(char::is_control, "?");
            let button = Rect::new(x, area.y, w.saturating_sub(1), 1);
            let number = Rect::new(x, area.y.saturating_add(1), button.width, 1);
            f.render_widget(Line::from(label).centered().style(style), button);
            f.render_widget(
                Line::from(id.saturating_add(1).to_string())
                    .centered()
                    .style(style),
                number,
            );
            x = x.saturating_add(w);
        }
    }
}

fn button_width(token: &str, id: usize) -> usize {
    token
        .width()
        .max(id.saturating_add(1).to_string().len())
        .saturating_add(3)
}
