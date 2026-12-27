//! Shared discovery limits and command-specific file selection.
use crate::common::{listing, ocd, tree};
use predicates::prelude::*;

#[test]
fn depth_counts_from_the_root_and_limits_date_lookup() {
    let dir = tree(&["A.txt", "sub/B.txt", "sub/deep/C.txt"]);
    for (depth, expected) in [("1", "B.txt"), ("2", "b.txt")] {
        ocd(&dir)
            .args(["mrn", "--yes", "--max-depth", depth, "s l"])
            .assert()
            .success();
        let entries = listing(&dir);
        assert!(entries.iter().any(|name| name == "a.txt"));
        assert!(entries.contains(&format!("sub/{expected}")));
        assert!(entries.iter().any(|name| name == "sub/deep/C.txt"));
    }

    let dir = tree(&["sub/20240101.jpg", "sub/deep/20240231.jpg"]);
    ocd(&dir)
        .args(["tss", "--max-depth", "1", "--dry-run"])
        .assert()
        .success()
        .stdout("");
    ocd(&dir)
        .args(["tss", "--max-depth", "2", "--yes"])
        .assert()
        .success();
    assert!(dir.path().join("2024-01-01/20240101.jpg").exists());
    assert!(dir.path().join("sub/deep/20240231.jpg").exists());
}

#[test]
fn ambiguous_or_zero_depth_is_rejected_before_selection() {
    let dir = tree(&["A.txt"]);
    for command in ["mrn", "tss"] {
        for flags in [
            vec!["--max-depth", "0"],
            vec!["--max-depth", "2", "--recurse"],
        ] {
            let mut cmd = ocd(&dir);
            cmd.arg(command).args(flags);
            if command == "mrn" {
                cmd.arg("s l");
            }
            cmd.assert()
                .code(2)
                .stderr(predicate::str::contains("--max-depth"));
        }
    }
    ocd(&dir)
        .args(["mrn", "--max-depth", "1", "s l", "**/*.txt"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("--max-depth"));
    assert_eq!(listing(&dir), ["A.txt"]);
}

#[test]
fn mrn_includes_hidden_descendants_and_glob_still_supersedes_recurse() {
    let dir = tree(&["A.txt", ".hidden/B.txt", "sub/C.txt", ".D.txt"]);
    ocd(&dir)
        .args(["mrn", "--recurse", "--yes", "s l", "A*.txt"])
        .assert()
        .success();
    assert!(dir.path().join("a.txt").exists());
    assert!(dir.path().join("sub/C.txt").exists());
    ocd(&dir)
        .args(["mrn", "--max-depth", "2", "--yes", "s l"])
        .assert()
        .success();
    assert_eq!(
        listing(&dir),
        [
            ".d.txt",
            ".hidden/",
            ".hidden/b.txt",
            "a.txt",
            "sub/",
            "sub/c.txt"
        ]
    );
}

#[test]
fn extensions_apply_before_date_lookup_numbering_and_extension_changes() {
    let dir = tree(&[
        "A.TXT",
        "B.md",
        "C.txt.bak",
        "D.20230231.jpg",
        "E.notxt",
        "F",
    ]);
    ocd(&dir)
        .args([
            "mrn",
            "--extensions",
            ".txt,LOG",
            "--extensions",
            "mD",
            "--sort",
            "created",
            "--yes",
            "s l,em 'dat'",
        ])
        .assert()
        .success();
    assert_eq!(
        listing(&dir),
        [
            "C.txt.bak",
            "D.20230231.jpg",
            "E.notxt",
            "F",
            "a.dat",
            "b.dat"
        ]
    );
}

#[test]
fn glob_and_extensions_intersect_without_filtering_parent_directories() {
    let dir = tree(&[
        "sub/keep.txt",
        "sub/keep.md",
        "sub/miss.txt",
        "sub/keep2.TXT",
    ]);
    ocd(&dir)
        .args([
            "mrn",
            "--extensions",
            "txt",
            "--yes",
            "p '{X}' '{sng}'",
            "sub/keep*",
        ])
        .assert()
        .success();
    assert_eq!(
        listing(&dir),
        [
            "sub/",
            "sub/1.txt",
            "sub/2.TXT",
            "sub/keep.md",
            "sub/miss.txt"
        ]
    );
}

#[test]
fn extension_filters_reject_invalid_lists_and_non_file_modes() {
    let dir = tree(&["dir.txt/A.txt"]);
    for value in ["", ".", "jpg,,png", "tar.gz", "bad/path", "bad\\path"] {
        ocd(&dir)
            .args(["mrn", "--extensions", value, "s l"])
            .assert()
            .code(2)
            .stderr(predicate::str::contains("--extensions"));
    }
    for mode in ["directories", "all"] {
        ocd(&dir)
            .args(["mrn", "--mode", mode, "--extensions", "txt", "--yes", "s l"])
            .assert()
            .code(1)
            .stderr(predicate::str::contains(
                "--extensions requires --mode files",
            ));
    }
    assert_eq!(listing(&dir), ["dir.txt/", "dir.txt/A.txt"]);
}
