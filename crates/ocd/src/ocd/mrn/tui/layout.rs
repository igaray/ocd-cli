//! Panel rectangles are measured from the screen, never the previous panel.
use ratatui::layout::Rect;

pub(super) const fn supported(screen: Rect) -> bool {
    screen.width >= 72 && screen.height >= 20
}

// Inside the listing border, above the status and program rows.
pub(super) const fn full(screen: Rect) -> Rect {
    Rect::new(
        screen.x.saturating_add(1),
        screen.y.saturating_add(1),
        screen.width.saturating_sub(2),
        screen.height.saturating_sub(4),
    )
}

pub(super) const fn options(screen: Rect) -> Rect {
    let area = full(screen);
    Rect::new(
        area.x.saturating_add(area.width.saturating_sub(70) / 2),
        area.y,
        70,
        16,
    )
}

pub(super) const fn filename(screen: Rect) -> Rect {
    Rect {
        height: 11,
        ..full(screen)
    }
}

pub(super) fn content(screen: Rect, lines: usize) -> Rect {
    let mut area = full(screen);
    area.height = area
        .height
        .min(u16::try_from(lines).unwrap_or(u16::MAX).saturating_add(2));
    area
}

pub(super) fn help_text(inner: Rect) -> Rect {
    let width = inner.width.min(72);
    Rect {
        x: inner
            .x
            .saturating_add(inner.width.saturating_sub(width) / 2),
        width,
        ..inner
    }
}
