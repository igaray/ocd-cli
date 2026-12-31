//! `--git` moves files with `git mv`, in a temporary repository.

use crate::common::listing;
use crate::common::ocd;
use crate::common::tree;
use assert_fs::TempDir;
use predicates::prelude::*;
use std::process::Command;

/// Runs git in `dir` without the user's configuration, and returns its output.
fn git(dir: &TempDir, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(dir.path())
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.quotepath=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// A repository in which `files` are committed.
fn repository(files: &[&str]) -> TempDir {
    let dir = tree(files);
    git(&dir, &["init", "--quiet"]);
    git(&dir, &["add", "--all"]);
    git(&dir, &["commit", "--quiet", "--message", "initial"]);
    dir
}

#[test]
fn mrn_renames_tracked_files_with_git() {
    let dir = repository(&["a.txt"]);
    ocd(&dir)
        .args(["mrn", "--noui", "--yes", "--git", "i 0 'x-'"])
        .assert()
        .success();
    assert_eq!(listing(&dir).last().unwrap(), "x-a.txt");
    assert_eq!(
        git(&dir, &["status", "--porcelain"]),
        "R  a.txt -> x-a.txt\n"
    );
}

#[test]
fn tss_moves_tracked_images_with_git() {
    let dir = repository(&["2024-02-29_a.jpg"]);
    ocd(&dir).args(["tss", "--yes", "--git"]).assert().success();
    assert_eq!(
        git(&dir, &["status", "--porcelain"]),
        "R  2024-02-29_a.jpg -> 2024-02-29/2024-02-29_a.jpg\n"
    );
}

/// This used to be ignored: the command reported success and renamed nothing.
#[test]
fn a_failing_git_mv_is_an_error_with_the_message_from_git() {
    let dir = repository(&["tracked.txt"]);
    let untracked = "Not Tracked.txt";
    std::fs::write(dir.path().join(untracked), "").unwrap();
    ocd(&dir)
        .args(["mrn", "--noui", "--yes", "--git", "r s u"])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with(
            "Error: failed to move ./Not Tracked.txt to ./Not_Tracked.txt: `git mv` failed (",
        ))
        .stderr(predicate::str::contains("not under version control"));
    assert!(dir.path().join(untracked).exists());
}

#[test]
fn git_outside_a_repository_is_an_error() {
    let dir = tree(&["One File.txt"]);
    ocd(&dir)
        .args(["mrn", "--noui", "--silent", "--yes", "--git", "r s u"])
        .env("GIT_CEILING_DIRECTORIES", dir.path())
        .assert()
        .code(1)
        .stdout("")
        .stderr(predicate::str::contains("`git mv` failed ("));
    assert_eq!(listing(&dir), ["One File.txt"]);
}

#[test]
fn date_sort_stages_one_combined_move() {
    let dir = repository(&["20240229_Trip.JPG"]);
    ocd(&dir)
        .args([
            "mrn",
            "--noui",
            "--yes",
            "--git",
            "tss p,d 0 9,s l,em 'jpg'",
        ])
        .assert()
        .success();
    assert_eq!(
        git(&dir, &["status", "--porcelain"]),
        "R  20240229_Trip.JPG -> 2024-02-29/trip.jpg\n"
    );
}

#[test]
fn history_distinguishes_applied_failed_and_not_attempted_after_git_failure() {
    let dir = repository(&["a.txt", "c.txt"]);
    std::fs::write(dir.path().join("b.txt"), "untracked").unwrap();
    ocd(&dir)
        .args([
            "mrn",
            "--batch",
            "--yes",
            "--git",
            "--undo",
            "--history-db",
            "runs.db",
            "--extensions",
            "txt",
            "i 0 'new-'",
        ])
        .assert()
        .failure();
    let db = rusqlite::Connection::open(dir.path().join("runs.db")).unwrap();
    let outcomes: String = db
        .query_row(
            "SELECT group_concat(outcome,',') FROM (SELECT outcome FROM files ORDER BY position)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(outcomes, "applied,failed,not_attempted");
    let counts: String = db
        .query_row(
            "SELECT outcome||':'||completed_count||':'||undo_outcome FROM runs",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(counts, "partial:1:written");
    assert!(dir.path().join("undo.sh").is_file());
}
