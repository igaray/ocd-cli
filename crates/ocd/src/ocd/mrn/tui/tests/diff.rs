use super::super::{
    KeyCode,
    diff::{ADDED, REMOVED},
};
use super::{App, Duration, app, fs, press, ready, screen};
use ratatui::{Terminal, backend::TestBackend, style::Color};
use std::time::Instant;

fn colored(app: &mut App, color: Color) -> String {
    let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();
    terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .filter(|c| c.bg == color)
        .map(ratatui::buffer::Cell::symbol)
        .collect()
}

fn wait(app: &mut App, done: impl Fn(&App) -> bool) {
    for _ in 0..500 {
        app.highlights(Instant::now());
        if done(app) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("background highlights timed out")
}
#[test]
fn debounce_does_not_gate_approval_and_includes_offscreen_rows() {
    let (dir, mut app) = app("r 'E' ' '");
    for n in 0..50 {
        fs::write(dir.path().join(format!("E{n}.txt")), "").unwrap();
    }
    app.refresh(true);
    ready(&mut app);
    let since = app.listing.since.unwrap();
    assert!(!app.highlights(since + Duration::from_millis(249)));
    assert_eq!(app.reviewed_plan().unwrap().changes.len(), 51);
    assert!(app.listing.work.result.is_none());
    app.highlights(since + Duration::from_millis(250));
    wait(&mut app, |a| a.listing.work.result.is_some());
    assert_eq!(app.listing.work.result.as_ref().unwrap().len(), 51);
    check_listing_colors(&mut app);
    app.refresh(false);
    assert!(app.listing.work.result.is_none());
}

fn check_listing_colors(app: &mut App) {
    let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();
    let buffer = terminal.backend().buffer();
    for (y, bg) in [(1, Color::Black), (2, Color::Reset)] {
        let old = buffer.cell((5, y)).unwrap();
        let new = buffer.cell((53, y)).unwrap();
        assert_eq!((old.symbol(), old.fg, old.bg), ("E", Color::Red, bg));
        assert_eq!((new.symbol(), new.fg, new.bg), (" ", Color::Green, bg));
    }
}

#[test]
fn trace_tracks_deletion_then_insertion_without_coloring_notes() {
    let (_dir, mut app) = app("d 0 1,i 0 'Y'");
    ready(&mut app);
    press(&mut app, KeyCode::F(2));
    let since = app.listing.since.unwrap();
    app.highlights(since + Duration::from_millis(250));
    screen(&mut app);
    wait(&mut app, |a| a.transition.result.is_some());
    assert_eq!(colored(&mut app, ADDED), "Y");
    press(&mut app, KeyCode::Home);
    screen(&mut app);
    wait(&mut app, |a| a.transition.result.is_some());
    assert_eq!(colored(&mut app, REMOVED), "E");
    assert_eq!(colored(&mut app, ADDED), "");
}
