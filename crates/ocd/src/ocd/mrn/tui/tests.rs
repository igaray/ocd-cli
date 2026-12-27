use super::{Action, App, Event, MassRenameArgs};
use clap::Parser;
use std::{fs, time::Duration};

#[derive(Parser)]
struct Cli {
    #[command(flatten)]
    args: MassRenameArgs,
}

fn app(rule: &str) -> (tempfile::TempDir, App) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("Example.txt"), "test").unwrap();
    let mut config = Cli::parse_from(["mrn", rule]).args;
    dir.path().clone_into(&mut config.traversal.dir);
    let mut app = App::new(&config);
    app.visible = true;
    (dir, app)
}

fn ready(app: &mut App) {
    for _ in 0..500 {
        if app.receive().unwrap() {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("preview timed out")
}

#[test]
fn edits_invalidate_pending_or_ready_plans() {
    let (_dir, mut app) = app("s l");
    app.edit(Event::Paste(",s u".into()));
    assert!(matches!(app.enter().unwrap(), Action::Stay));
    ready(&mut app);
    assert!(matches!(app.enter().unwrap(), Action::Apply));
    app.edit(Event::Paste(",r".into()));
    assert!(matches!(app.enter().unwrap(), Action::Stay));
    ready(&mut app);
    assert!(app.preview.as_ref().unwrap().error.is_some());
    assert!(matches!(app.enter().unwrap(), Action::Stay));
}

#[test]
fn changes_after_review_require_a_new_preview() {
    for file in ["Example.txt", "new.txt"] {
        let (dir, mut app) = app("p '{X}' 'new'");
        ready(&mut app);
        assert!(app.preview.as_ref().unwrap().error.is_none());
        fs::write(dir.path().join(file), "changed contents").unwrap();
        assert!(matches!(app.enter().unwrap(), Action::Stay));
        assert!(app.preview.as_ref().unwrap().error.is_some());
    }
}

#[test]
fn unchanged_random_draw_survives_edit_and_multiline_paste_is_blocked() {
    let (_dir, mut app) = app("p '{X}' '{rng}'");
    ready(&mut app);
    let (_, first, _) = app.pair(app.files().first().unwrap());
    app.edit(Event::Paste(",s l".into()));
    ready(&mut app);
    let (_, second, _) = app.pair(app.files().first().unwrap());
    assert_eq!(first, second);
    app.edit(Event::Paste("s l\n".into()));
    assert!(matches!(app.enter().unwrap(), Action::Stay));
}
