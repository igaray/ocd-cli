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
