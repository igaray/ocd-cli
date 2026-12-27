//! `--undo` writes `undo.sh` from what was actually done.

use crate::common::listing;
use crate::common::ocd;
use crate::common::tree;
use assert_fs::prelude::*;
use predicates::prelude::*;
use std::process::Command;

/// Runs the undo script with `sh` in `dir`.
fn run_undo(dir: &assert_fs::TempDir) {
    let status = Command::new("sh")
        .arg("undo.sh")
        .current_dir(dir.path())
        .status()
        .unwrap();
    assert!(status.success());
    std::fs::remove_file(dir.path().join("undo.sh")).unwrap();
}

#[test]
fn undo_restores_the_original_word_boundaries() {
    let dir = tree(&["XMLHttpRequest007.TXT"]);
    ocd(&dir)
        .args(["mrn", "--noui", "--yes", "--undo", "s l u"])
        .assert()
        .success();
    dir.child("xml_http_request_007.TXT")
        .assert(predicate::path::exists());
    run_undo(&dir);
    assert_eq!(listing(&dir), ["XMLHttpRequest007.TXT"]);
}

#[test]
fn undo_script_reverses_renames_last_first() {
    let dir = tree(&["One File.txt", "Two File.txt"]);
    ocd(&dir)
        .args(["mrn", "--noui", "-v", "--yes", "--undo", "r s u"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Creating undo script.\n"));
    dir.child("undo.sh")
        .assert("mv './Two_File.txt' './Two File.txt'\nmv './One_File.txt' './One File.txt'\n");
    run_undo(&dir);
    assert_eq!(listing(&dir), ["One File.txt", "Two File.txt"]);
}

#[test]
fn undo_script_moves_files_back_and_removes_the_directories_it_made() {
    let dir = tree(&["20240229_x.png", "20240229_y.png", "20210303_z.png"]);
    ocd(&dir)
        .args(["tss", "--yes", "--undo"])
        .assert()
        .success();
    dir.child("undo.sh").assert(
        "mv './2024-02-29/20240229_y.png' './20240229_y.png'\n\
         mv './2024-02-29/20240229_x.png' './20240229_x.png'\n\
         rmdir './2024-02-29'\n\
         mv './2021-03-03/20210303_z.png' './20210303_z.png'\n\
         rmdir './2021-03-03'\n",
    );
    run_undo(&dir);
    assert_eq!(
        listing(&dir),
        ["20210303_z.png", "20240229_x.png", "20240229_y.png"]
    );
}

#[test]
fn a_directory_that_already_existed_is_not_removed() {
    let dir = tree(&["20240229_x.png", "2024-02-29/keep.txt"]);
    ocd(&dir)
        .args(["tss", "--yes", "--undo"])
        .assert()
        .success();
    dir.child("undo.sh")
        .assert("mv './2024-02-29/20240229_x.png' './20240229_x.png'\n");
}

/// Quotes, dollar signs and backticks in a name must not be read by the shell.
#[test]
fn names_with_shell_characters_survive_the_round_trip() {
    let name = "it's \"$HOME\" `x`.txt";
    let dir = tree(&[name]);
    ocd(&dir)
        .args(["mrn", "--noui", "--yes", "--undo", "i 0 'new '"])
        .assert()
        .success();
    assert_eq!(
        listing(&dir),
        [format!("new {name}"), "undo.sh".to_string()]
    );
    run_undo(&dir);
    assert_eq!(listing(&dir), [name]);
}

#[test]
fn an_existing_undo_script_is_not_overwritten() {
    let dir = tree(&["One File.txt"]);
    dir.child("undo.sh").write_str("precious\n").unwrap();
    ocd(&dir)
        .args(["mrn", "--noui", "--silent", "--yes", "--undo", "r s u"])
        .assert()
        .code(1)
        .stdout("")
        .stderr("Error: undo.sh already exists; move it away or run without --undo\n");
    dir.child("undo.sh").assert("precious\n");
    dir.child("One File.txt").assert(predicate::path::exists());
}

#[test]
fn nothing_to_do_writes_no_undo_script() {
    let dir = tree(&["fine.txt"]);
    ocd(&dir)
        .args(["mrn", "--noui", "--yes", "--undo", "r s u"])
        .assert()
        .success();
    dir.child("undo.sh").assert(predicate::path::missing());
}

#[test]
fn dry_run_does_not_create_an_undo_script() {
    let dir = tree(&["One File.txt"]);
    ocd(&dir)
        .args(["mrn", "--noui", "--dry-run", "--undo", "r s u"])
        .assert()
        .success();
    dir.child("undo.sh").assert(predicate::path::missing());
}

/// Without `--yes` and without a terminal the confirmation is declined.
#[test]
fn declining_the_confirmation_does_not_create_an_undo_script() {
    let dir = tree(&["One File.txt"]);
    ocd(&dir)
        .args(["mrn", "--noui", "--undo", "r s u"])
        .assert()
        .success();
    dir.child("undo.sh").assert(predicate::path::missing());
    assert_eq!(listing(&dir), ["One File.txt"]);
}

/// The second rename fails because its directory is read-only. The script
/// must describe only the first one.
#[cfg(unix)]
#[test]
fn after_a_failure_the_undo_script_covers_only_what_was_done() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tree(&["a/One File.txt", "b/Two File.txt"]);
    let locked = dir.path().join("b");
    let set_mode = |mode| std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(mode));
    set_mode(0o555).unwrap();
    let assert = ocd(&dir)
        .args(["mrn", "--noui", "--yes", "--undo", "--recurse", "r s u"])
        .assert();
    set_mode(0o755).unwrap();
    assert.code(1).stderr(predicate::str::starts_with(
        "Error: failed to move ./b/Two File.txt to ./b/Two_File.txt: ",
    ));
    dir.child("undo.sh")
        .assert("mv './a/One_File.txt' './a/One File.txt'\n");
    assert_eq!(
        listing(&dir),
        ["a/", "a/One_File.txt", "b/", "b/Two File.txt", "undo.sh"]
    );
}

#[test]
fn undo_reverses_selected_order_not_lexical_order() {
    let dir = tree(&["track10.txt", "track2.txt"]);
    ocd(&dir)
        .args(["mrn", "--noui", "--yes", "--undo", "p '{X}' '{sng}'"])
        .assert()
        .success()
        .stdout("rename ./track2.txt  to ./1.txt\nrename ./track10.txt to ./2.txt\n");
    dir.child("undo.sh")
        .assert("mv './2.txt' './track10.txt'\nmv './1.txt' './track2.txt'\n");
    run_undo(&dir);
    assert_eq!(listing(&dir), ["track10.txt", "track2.txt"]);
}

#[test]
fn date_sort_undo_restores_a_recursive_source_in_one_move() {
    let dir = tree(&["photos/in/20240229 Summer Trip.JPG"]);
    ocd(&dir)
        .args([
            "mrn",
            "--noui",
            "--dir",
            "photos",
            "--recurse",
            "--yes",
            "--undo",
            "tss e p,p '{D} {X}' '{2}',s l u,em 'jpg'",
        ])
        .assert()
        .success();
    dir.child("undo.sh").assert("mv 'photos/2024-02-29/summer_trip.jpg' 'photos/in/20240229 Summer Trip.JPG'\nrmdir 'photos/2024-02-29'\n");
    run_undo(&dir);
    assert_eq!(
        listing(&dir),
        [
            "photos/",
            "photos/in/",
            "photos/in/20240229 Summer Trip.JPG"
        ]
    );
}
