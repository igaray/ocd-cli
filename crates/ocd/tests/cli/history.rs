//! Only disposable, explicitly opted-in databases. Never use a personal history.
use crate::common::{ocd, tree};
use predicates::prelude::*;
use rusqlite::Connection;

fn scalar(db: &Connection, sql: &str) -> String {
    db.query_row(sql, [], |row| row.get(0)).unwrap()
}

#[test]
fn dry_run_then_real_batch_preserve_order_and_skip_the_database() {
    let dir = tree(&["Example Song.txt", "keep.txt"]);
    let rule = "r ' ' '_',p '{X}' '{sng}-{rng1-1}-{1}'";
    for flag in ["--dry-run", "--yes"] {
        ocd(&dir)
            .args(["mrn", "--batch", "--history-db", "runs.sqlite3", flag, rule])
            .assert()
            .success()
            .stderr("");
    }
    let db = Connection::open(dir.path().join("runs.sqlite3")).unwrap();
    assert_eq!(
        scalar(
            &db,
            "SELECT group_concat(outcome,',') FROM (SELECT outcome FROM runs ORDER BY id)"
        ),
        "dry_run,success"
    );
    assert_eq!(scalar(&db, "SELECT program FROM runs WHERE id=2"), rule);
    assert_eq!(
        scalar(
            &db,
            "SELECT canonical FROM instructions WHERE run_id=1 AND position=1"
        ),
        "r s u"
    );
    assert_eq!(
        scalar(
            &db,
            "SELECT final_name FROM files WHERE run_id=2 AND position=1"
        ),
        "1-1-Example_Song.txt"
    );
    assert_eq!(
        scalar(
            &db,
            "SELECT outcome FROM files WHERE run_id=1 AND position=2"
        ),
        "planned"
    );
    assert_eq!(
        scalar(
            &db,
            "SELECT cast(count(*) as text) FROM observations WHERE kind='random'"
        ),
        "4"
    );
    assert_eq!(
        scalar(&db, "SELECT cast(sum(selected_count) as text) FROM runs"),
        "4"
    );
    assert_eq!(
        scalar(
            &db,
            "SELECT coalesce(root,'private') FROM run_options WHERE run_id=1"
        ),
        "private"
    );
}

#[test]
fn declined_invalid_and_disabled_runs_never_create_history() {
    let dir = tree(&["sample.txt"]);
    for rule in ["s u", "bad rule"] {
        let result = ocd(&dir)
            .args(["mrn", "--noui", "--history-db", "runs.db", rule])
            .write_stdin("n\n")
            .assert();
        if rule == "s u" {
            result.success();
        } else {
            result.failure();
        }
    }
    ocd(&dir)
        .args(["mrn", "--batch", "--no-history", "--dry-run", "s u"])
        .assert()
        .success();
    assert!(!dir.path().join("runs.db").exists());
}

#[test]
fn optional_physical_observations_and_dates() {
    let dir = tree(&["20240229 Trip.jpg"]);
    for capture in [false, true] {
        let mut cmd = ocd(&dir);
        cmd.args([
            "mrn",
            "--batch",
            "--dry-run",
            "--history-db",
            "runs.db",
            "--extensions",
            "jpg",
        ]);
        if capture {
            cmd.args(["--history-root", "--history-digests"]);
        }
        cmd.arg("tss p,p '{X}' '{sha}'")
            .assert()
            .success()
            .stderr("");
    }
    let db = Connection::open(dir.path().join("runs.db")).unwrap();
    assert_eq!(
        scalar(
            &db,
            "SELECT group_concat(run_id) FROM observations WHERE kind='sha256'"
        ),
        "2"
    );
    assert_eq!(
        scalar(
            &db,
            "SELECT value FROM observations WHERE kind='date_path' LIMIT 1"
        ),
        "2024-02-29"
    );
    assert_eq!(
        scalar(&db, "SELECT extensions FROM run_options LIMIT 1"),
        r#"["jpg"]"#
    );
    assert_eq!(
        scalar(
            &db,
            "SELECT group_concat(run_id) FROM run_options WHERE root IS NOT NULL"
        ),
        "2"
    );
}

#[test]
fn invalid_store_warns_without_preventing_rename_or_overwriting_user_data() {
    let dir = tree(&["a.txt"]);
    let path = dir.path().join("other.db");
    std::fs::write(&path, "not a database").unwrap();
    ocd(&dir)
        .args([
            "mrn",
            "--batch",
            "--yes",
            "--history-db",
            "other.db",
            "i 0 'new-'",
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("could not save MRN history"));
    assert!(dir.path().join("new-a.txt").exists());
    assert_eq!(std::fs::read_to_string(path).unwrap(), "not a database");
}

#[test]
fn orphan_sidecar_is_not_adopted_or_removed() {
    let dir = tree(&["a.txt"]);
    let path = dir.path().join("history.db-wal");
    std::fs::write(&path, "keep").unwrap();
    ocd(&dir)
        .args([
            "mrn",
            "--batch",
            "--yes",
            "--history-db",
            "history.db",
            "i 0 'new-'",
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("could not save MRN history"));
    assert!(dir.path().join("new-a.txt").exists());
    assert_eq!(std::fs::read_to_string(path).unwrap(), "keep");
    assert!(!dir.path().join("history.db").exists());
}
