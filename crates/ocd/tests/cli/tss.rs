//! Command-line behavior of `ocd tss`, pinned before refactoring.
//! Tests marked CURRENT BEHAVIOR record output that is questionable but must
//! change only on purpose.
//!
//! Every image here has a date in its name. An image without one falls back to
//! EXIF data and then to the file creation time. A file a test creates is
//! created today and is skipped, unless the run crosses midnight, so that
//! fallback is covered by unit tests in `date.rs` instead.

use crate::common::listing;
use crate::common::ocd;
use crate::common::tree;
use assert_fs::prelude::*;
use predicates::prelude::*;

const IMAGES: [&str; 3] = [
    "20240229_x.png",
    "3 March 2021.jpeg",
    "IMG 2023-01-05 a.jpg",
];

/// CURRENT BEHAVIOR: month and day are not zero-padded, and the destination
/// column is padded with trailing spaces.
#[test]
fn dry_run_prints_the_plan_and_changes_nothing() {
    let dir = tree(&IMAGES);
    ocd(&dir)
        .args(["tss", "--dry-run"])
        .assert()
        .success()
        .stdout(
            "./20240229_x.png       moved to ./2024-2-29\n\
             ./3 March 2021.jpeg    moved to ./2021-3-3 \n\
             ./IMG 2023-01-05 a.jpg moved to ./2023-1-5 \n",
        )
        .stderr("");
    assert_eq!(listing(&dir), IMAGES);
}

#[test]
fn high_verbosity_prints_the_long_plan_with_the_date_source() {
    let dir = tree(&["20240229_x.png"]);
    let rule = "-".repeat(80);
    let expected = format!(
        "{rule}\nResult:\n  move\n    * date source: Some(Filename)\n    - ./20240229_x.png\n    > ./2024-2-29\n"
    );
    ocd(&dir)
        .args(["tss", "--dry-run", "-vv"])
        .assert()
        .success()
        .stdout(expected);
}

#[test]
fn yes_moves_each_image_into_a_directory_named_after_its_date() {
    let dir = tree(&IMAGES);
    ocd(&dir).args(["tss", "--yes"]).assert().success();
    assert_eq!(
        listing(&dir),
        [
            "2021-3-3/",
            "2021-3-3/3 March 2021.jpeg",
            "2023-1-5/",
            "2023-1-5/IMG 2023-01-05 a.jpg",
            "2024-2-29/",
            "2024-2-29/20240229_x.png",
        ]
    );
}

#[test]
fn files_that_are_hidden_or_not_images_are_left_alone() {
    let dir = tree(&[
        ".2024-02-29.jpg",
        "2024-02-29 notes.txt",
        "sub/2024-02-29.jpg",
    ]);
    ocd(&dir)
        .args(["tss", "--yes"])
        .assert()
        .success()
        .stdout("");
    assert_eq!(
        listing(&dir),
        [
            ".2024-02-29.jpg",
            "2024-02-29 notes.txt",
            "sub/",
            "sub/2024-02-29.jpg"
        ]
    );
}

/// CURRENT BEHAVIOR: files found in subdirectories move to date directories
/// directly below the directory `tss` runs in, not next to the file.
#[test]
fn recurse_moves_images_from_subdirectories_to_the_top() {
    let dir = tree(&["sub/2024-02-29.jpg"]);
    ocd(&dir)
        .args(["tss", "--yes", "--recurse"])
        .assert()
        .success();
    assert_eq!(
        listing(&dir),
        ["2024-2-29/", "2024-2-29/2024-02-29.jpg", "sub/"]
    );
}

#[test]
fn undo_script_moves_files_back_and_removes_the_directories() {
    let dir = tree(&["20240229_x.png"]);
    ocd(&dir)
        .args(["tss", "--yes", "--undo"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Creating undo script.\n"));
    dir.child("undo.sh")
        .assert("mv \"./2024-2-29/20240229_x.png\" \"./20240229_x.png\"\nrmdir ./2024-2-29\n");
}

#[test]
fn silent_prints_nothing() {
    let dir = tree(&["20240229_x.png"]);
    ocd(&dir)
        .args(["tss", "--yes", "--silent"])
        .assert()
        .success()
        .stdout("");
    assert_eq!(listing(&dir), ["2024-2-29/", "2024-2-29/20240229_x.png"]);
}

/// This used to panic.
#[test]
fn source_option_is_reported_as_not_implemented() {
    let dir = tree(&["20240229_x.png"]);
    ocd(&dir)
        .args(["tss", "--yes", "--source"])
        .assert()
        .code(1)
        .stderr("Error: --source is not implemented yet\n");
    assert_eq!(listing(&dir), ["20240229_x.png"]);
}
