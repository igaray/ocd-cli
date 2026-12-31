//! A plan that would overwrite or lose a file, or move one out of its
//! directory, is rejected before anything changes, also under `--dry-run`.

use crate::common::listing;
use crate::common::ocd;
use crate::common::tree;
use assert_fs::prelude::*;
use predicates::prelude::*;

/// Runs `ocd` with `args`, expects it to refuse the plan with `problem`, and
/// returns nothing: the caller checks the tree.
fn refused(dir: &assert_fs::TempDir, args: &[&str], problem: &str) {
    ocd(dir)
        .args(args)
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with(
            "Error: unsafe plan, nothing was changed:\n",
        ))
        .stderr(predicate::str::contains(problem));
}

#[test]
fn style_collisions_leave_both_originals_untouched() {
    let dir = tree(&[]);
    dir.child("Track01.txt").write_str("one").unwrap();
    dir.child("Track-01.txt").write_str("two").unwrap();
    for mode in ["--dry-run", "--yes"] {
        refused(
            &dir,
            &["mrn", "--noui", mode, "--undo", "s l u"],
            "would both become `./track_01.txt`",
        );
        assert_eq!(listing(&dir), ["Track-01.txt", "Track01.txt"]);
        dir.child("Track01.txt").assert("one");
        dir.child("Track-01.txt").assert("two");
    }
}

#[test]
fn two_files_that_would_get_the_same_name_are_refused() {
    let dir = tree(&[]);
    dir.child("a 1.txt").write_str("one").unwrap();
    dir.child("a_1.txt").write_str("two").unwrap();
    dir.child("b 2.txt").write_str("three").unwrap();
    dir.child("b-2.txt").write_str("four").unwrap();
    let problem = "`./b 2.txt` and `./b-2.txt` would both become `./b_2.txt`";
    for mode in ["--yes", "--dry-run"] {
        refused(&dir, &["mrn", "--noui", mode, "r s u,r d u"], problem);
    }
    assert_eq!(listing(&dir), ["a 1.txt", "a_1.txt", "b 2.txt", "b-2.txt"]);
    dir.child("a_1.txt").assert("two");
}

#[test]
fn a_name_that_is_already_taken_is_refused() {
    let dir = tree(&[]);
    dir.child("a 1.txt").write_str("one").unwrap();
    dir.child("a_1.txt").write_str("two").unwrap();
    refused(
        &dir,
        &["mrn", "--noui", "--yes", "r s u"],
        "`./a 1.txt` would overwrite `./a_1.txt`, which already exists",
    );
    dir.child("a 1.txt").assert("one");
    dir.child("a_1.txt").assert("two");
}

#[test]
fn a_rename_onto_a_file_the_plan_also_renames_is_refused() {
    let dir = tree(&["a.txt", "aa.txt"]);
    refused(
        &dir,
        &["mrn", "--noui", "--yes", "i 0 'a'"],
        "`./a.txt` would become `./aa.txt`, which the plan also renames",
    );
    assert_eq!(listing(&dir), ["a.txt", "aa.txt"]);
}

#[test]
fn renaming_a_directory_and_a_file_inside_it_is_refused() {
    let dir = tree(&["Some Dir/Some File.txt"]);
    refused(
        &dir,
        &[
            "mrn",
            "--noui",
            "--yes",
            "--recurse",
            "--mode",
            "all",
            "r s u",
        ],
        "`./Some Dir/Some File.txt` is inside `./Some Dir`, which the plan also renames",
    );
    assert_eq!(listing(&dir), ["Some Dir/", "Some Dir/Some File.txt"]);
}

#[test]
fn images_with_the_same_name_and_date_are_refused() {
    let dir = tree(&["one/2024-02-29.jpg", "two/2024-02-29.jpg"]);
    refused(
        &dir,
        &["tss", "--yes", "--recurse"],
        "`./one/2024-02-29.jpg` and `./two/2024-02-29.jpg` would both become \
         `./2024-02-29/2024-02-29.jpg`",
    );
    assert_eq!(
        listing(&dir),
        ["one/", "one/2024-02-29.jpg", "two/", "two/2024-02-29.jpg"]
    );
}

#[test]
fn an_image_already_present_in_its_date_directory_is_refused() {
    let dir = tree(&[]);
    dir.child("2024-02-29.jpg").write_str("new").unwrap();
    dir.child("2024-02-29/2024-02-29.jpg")
        .write_str("old")
        .unwrap();
    for args in [
        &["tss", "--yes"][..],
        &["tss", "--recurse", "--dry-run"],
        &["tss", "--recurse", "--yes"],
    ] {
        refused(
            &dir,
            args,
            "`./2024-02-29.jpg` would overwrite `./2024-02-29/2024-02-29.jpg`, which already exists",
        );
        dir.child("2024-02-29.jpg").assert("new");
        dir.child("2024-02-29/2024-02-29.jpg").assert("old");
    }
}

/// On a case-insensitive filesystem the new name "exists": it is the file itself.
#[test]
fn a_rename_that_only_changes_case_is_allowed() {
    let dir = tree(&["ABC.txt"]);
    ocd(&dir)
        .args(["mrn", "--noui", "--yes", "s l"])
        .assert()
        .success();
    assert_eq!(listing(&dir), ["abc.txt"]);
}

#[test]
fn a_rule_that_would_move_a_file_out_of_its_directory_is_refused() {
    let dir = tree(&["sub/a b.txt"]);
    for mode in ["--yes", "--dry-run"] {
        ocd(&dir)
            .args(["mrn", "--noui", mode, "--dir", "sub", "i 0 '../'"])
            .assert()
            .code(1)
            .stderr("Error: sub/a b.txt: `../a b.txt` is not a plain file name\n");
    }
    assert_eq!(listing(&dir), ["sub/", "sub/a b.txt"]);
}

#[test]
fn a_file_in_place_of_a_date_directory_blocks_even_earlier_moves() {
    let dir = tree(&["20240101.jpg", "20240229.jpg"]);
    dir.child("2024-02-29").write_str("occupied").unwrap();
    for flag in ["--dry-run", "--yes"] {
        refused(
            &dir,
            &["tss", flag, "--undo"],
            "`./2024-02-29` exists but is not a directory",
        );
        assert_eq!(
            listing(&dir),
            ["2024-02-29", "20240101.jpg", "20240229.jpg"]
        );
        dir.child("2024-02-29").assert("occupied");
    }
}

#[cfg(unix)]
#[test]
fn a_link_cannot_redirect_a_date_directory() {
    let dir = tree(&["20240229.jpg"]);
    let outside = tree(&[]);
    std::os::unix::fs::symlink(outside.path(), dir.path().join("2024-02-29")).unwrap();
    for flag in ["--dry-run", "--yes"] {
        refused(
            &dir,
            &["tss", flag, "--undo"],
            "required directory `./2024-02-29` is a symbolic link",
        );
        dir.child("20240229.jpg").assert(predicate::path::exists());
        dir.child("undo.sh").assert(predicate::path::missing());
        assert_eq!(listing(&outside), Vec::<String>::new());
    }
}

#[test]
fn date_sort_rejects_collisions_after_combining_moves_and_renames() {
    let dir = tree(&[]);
    let a = "one/20240229 Summer Trip.JPG";
    let b = "two/20240229 Summer_Trip.JPG";
    dir.child(a).write_str("one").unwrap();
    dir.child(b).write_str("two").unwrap();
    for flag in ["--dry-run", "--yes"] {
        refused(
            &dir,
            &[
                "mrn",
                "--noui",
                flag,
                "--undo",
                "--recurse",
                "tss p,d 0 9,s l u",
            ],
            "would both become `./2024-02-29/summer_trip.JPG`",
        );
        dir.child(a).assert("one");
        dir.child(b).assert("two");
        dir.child("2024-02-29").assert(predicate::path::missing());
        dir.child("undo.sh").assert(predicate::path::missing());
    }
}
