//! Command-line behavior of `ocd mrn`, pinned before refactoring.
//! Tests marked CURRENT BEHAVIOR record output that is questionable but must
//! change only on purpose.

use crate::common::listing;
use crate::common::ocd;
use crate::common::tree;
use assert_fs::prelude::*;
use predicates::prelude::*;

const RULE: &str =
    "--------------------------------------------------------------------------------";

#[test]
fn dry_run_prints_the_plan_and_changes_nothing() {
    let dir = tree(&["Hello World.TXT", "b_file.md", "sub/Inner File.txt"]);
    let expected = format!(
        "Verbosity: Low\n{RULE}\nResult:\n  rename\n    - ./Hello World.TXT\n    + ./hello_world.TXT\n"
    );
    ocd(&dir)
        .args(["mrn", "--dry-run", "cl,rsu"])
        .assert()
        .success()
        .stdout(expected)
        .stderr("");
    assert_eq!(
        listing(&dir),
        ["Hello World.TXT", "b_file.md", "sub/", "sub/Inner File.txt"]
    );
}

#[test]
fn yes_renames_files_and_leaves_directories_and_other_files() {
    let dir = tree(&["Hello World.TXT", "b_file.md", "Sub Dir/Inner File.txt"]);
    ocd(&dir)
        .args(["mrn", "--yes", "cl,rsu"])
        .assert()
        .success();
    assert_eq!(
        listing(&dir),
        [
            "Sub Dir/",
            "Sub Dir/Inner File.txt",
            "b_file.md",
            "hello_world.TXT"
        ]
    );
}

#[test]
fn recurse_renames_files_in_subdirectories() {
    let dir = tree(&["Top File.txt", "sub/Inner File.txt"]);
    ocd(&dir)
        .args(["mrn", "--yes", "--recurse", "rsu"])
        .assert()
        .success();
    assert_eq!(
        listing(&dir),
        ["Top_File.txt", "sub/", "sub/Inner_File.txt"]
    );
}

#[test]
fn mode_directories_renames_only_directories() {
    let dir = tree(&["Some File.txt", "Some Dir/keep.txt"]);
    ocd(&dir)
        .args(["mrn", "--yes", "--mode", "directories", "rsu"])
        .assert()
        .success();
    assert_eq!(
        listing(&dir),
        ["Some File.txt", "Some_Dir/", "Some_Dir/keep.txt"]
    );
}

/// This used to fail: the directory the command runs in was listed too, and
/// it has no name to rename.
#[test]
fn recurse_with_mode_directories_renames_directories_at_any_depth() {
    let dir = tree(&["Top Dir/keep.txt", "other/Low Dir/keep.txt"]);
    ocd(&dir)
        .args(["mrn", "--yes", "--recurse", "--mode", "directories", "rsu"])
        .assert()
        .success();
    assert_eq!(
        listing(&dir),
        [
            "Top_Dir/",
            "Top_Dir/keep.txt",
            "other/",
            "other/Low_Dir/",
            "other/Low_Dir/keep.txt"
        ]
    );
}

#[test]
fn glob_limits_the_files_renamed() {
    let dir = tree(&["A One.txt", "A Two.md"]);
    ocd(&dir)
        .args(["mrn", "--yes", "rsu", "*.md"])
        .assert()
        .success();
    assert_eq!(listing(&dir), ["A One.txt", "A_Two.md"]);
}

#[test]
fn dir_option_selects_the_directory() {
    let dir = tree(&["Outer File.txt", "inner/Inner File.txt"]);
    let expected = format!(
        "Verbosity: Low\n{RULE}\nResult:\n  rename\n    - inner/Inner File.txt\n    + inner/Inner_File.txt\n"
    );
    ocd(&dir)
        .args(["mrn", "--yes", "--dir", "inner", "rsu"])
        .assert()
        .success()
        .stdout(expected);
    assert_eq!(
        listing(&dir),
        ["Outer File.txt", "inner/", "inner/Inner_File.txt"]
    );
}

#[test]
fn undo_script_reverses_each_rename() {
    let dir = tree(&["One File.txt", "Two File.txt"]);
    ocd(&dir)
        .args(["mrn", "--yes", "--undo", "rsu"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Creating undo script.\n"));
    dir.child("undo.sh").assert(
        "mv \"./One_File.txt\" \"./One File.txt\"\nmv \"./Two_File.txt\" \"./Two File.txt\"\n",
    );
}

#[test]
fn dry_run_does_not_create_an_undo_script() {
    let dir = tree(&["One File.txt"]);
    ocd(&dir)
        .args(["mrn", "--dry-run", "--undo", "rsu"])
        .assert()
        .success();
    dir.child("undo.sh").assert(predicate::path::missing());
}

/// CURRENT BEHAVIOR: `--silent` hides the plan but still prints the verbosity line.
#[test]
fn silent_prints_only_the_verbosity_line() {
    let dir = tree(&["One File.txt"]);
    ocd(&dir)
        .args(["mrn", "--yes", "--silent", "rsu"])
        .assert()
        .success()
        .stdout("Verbosity: Silent\n");
    assert_eq!(listing(&dir), ["One_File.txt"]);
}

/// CURRENT BEHAVIOR: the error quotes the rules but not the position of the
/// invalid token.
#[test]
fn invalid_rules_fail_without_touching_files() {
    let dir = tree(&["One File.txt"]);
    for rules in ["zz", "p \"a\" \"b\""] {
        ocd(&dir)
            .args(["mrn", "--yes", rules])
            .assert()
            .code(1)
            .stdout("Verbosity: Low\n")
            .stderr(format!("Error: invalid rules `{rules}`: InvalidToken\n"));
    }
    assert_eq!(listing(&dir), ["One File.txt"]);
}

#[test]
fn missing_directory_is_an_error() {
    let dir = tree(&[]);
    ocd(&dir)
        .args(["mrn", "--yes", "--dir", "missing", "rsu"])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with(
            "Error: failed to list files in missing: ",
        ));
}

/// This used to panic.
#[test]
fn invalid_match_pattern_is_an_error() {
    let dir = tree(&["One File.txt"]);
    ocd(&dir)
        .args(["mrn", "--yes", "p 'a{2,1}' 'x'"])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with(
            "Error: invalid match pattern \"^a{2,1}$\": ",
        ));
    assert_eq!(listing(&dir), ["One File.txt"]);
}

#[test]
fn invalid_glob_is_an_error() {
    let dir = tree(&["One File.txt"]);
    ocd(&dir)
        .args(["mrn", "--yes", "rsu", "["])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with(
            "Error: invalid glob pattern `./[`: ",
        ));
}
