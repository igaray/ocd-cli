use super::super::{
    KeyCode::{Down, F, Left, Up},
    KeyModifiers,
};
use super::{App, Cli, Parser, fs, modified_arrow, press, ready};

#[test]
fn accepted_history_recalls_text_only_and_preserves_draft_caret_and_file_keys() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("history.db");
    let mut c = Cli::parse_from([
        "mrn",
        "--history-db",
        db.to_str().unwrap(),
        "--dry-run",
        "s l",
    ])
    .args;
    c.traversal.dir = dir.path().to_owned();
    fs::write(dir.path().join("Example.txt"), "").unwrap();
    fs::write(dir.path().join("Zulu.txt"), "").unwrap();
    let mut first = App::new(&c);
    ready(&mut first);
    assert!(!db.exists());
    first.record().unwrap().unwrap().finish(None).unwrap();
    c.input = Some("s u".to_owned());
    c.execution.dry_run = false;
    let mut next = App::new(&c);
    next.visible = true;
    ready(&mut next);
    assert_eq!(next.files().len(), 2);
    press(&mut next, Left);
    press(&mut next, Up);
    assert_eq!(next.editor.text, "s l");
    assert!(!next.config.execution.dry_run);
    ready(&mut next);
    modified_arrow(&mut next, Down, KeyModifiers::ALT);
    assert_eq!(next.selected, 1);
    press(&mut next, F(2));
    press(&mut next, Up);
    assert_eq!(next.selected, 0);
    press(&mut next, F(2));
    press(&mut next, Down);
    assert_eq!(next.editor.text, "s u");
    assert_eq!(next.editor.cursor, 2);
}

#[test]
fn late_occupancy_after_recording_marks_all_moves_unattempted() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("history.db");
    let mut c = Cli::parse_from(["mrn", "--history-db", db.to_str().unwrap(), "s l"]).args;
    c.traversal.dir = dir.path().to_owned();
    fs::write(dir.path().join("Source.txt"), "original").unwrap();
    let mut app = App::new(&c);
    ready(&mut app);
    // A different target name works on case-insensitive filesystems too.
    app.edit(super::Event::Paste(",i 0 'new-'".into()));
    ready(&mut app);
    let pending = app.record().unwrap().unwrap();
    let target = dir.path().join("new-source.txt");
    fs::write(&target, "late").unwrap();
    let err = app.revalidate(app.reviewed_plan().unwrap()).unwrap_err();
    pending
        .finish(Some(&crate::ocd::execution::Outcome::blocked(err)))
        .unwrap();
    assert_eq!(fs::read_to_string(target).unwrap(), "late");
    let db = rusqlite::Connection::open(db).unwrap();
    let status: String = db
        .query_row("SELECT outcome FROM files", [], |r| r.get(0))
        .unwrap();
    assert_eq!(status, "not_attempted");
}
