//! Command-line behavior of `ocd pkb bmcleaner` and of the unimplemented subcommands.

use crate::common::ocd;
use crate::common::tree;
use assert_fs::prelude::*;
use predicates::prelude::*;

#[test]
fn missing_required_input_is_rejected() {
    ocd(&tree(&[]))
        .args(["pkb", "bmcleaner"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(predicate::str::contains("<INPUT>"));
}

#[test]
fn fatal_bmcleaner_error_returns_nonzero() {
    ocd(&tree(&[]))
        .args(["pkb", "bmcleaner", "guaranteed-missing.md"])
        .assert()
        .code(1)
        .stdout("")
        .stderr(predicate::str::starts_with(
            "Error: failed to open guaranteed-missing.md: ",
        ));
}

/// Bare file names, including the default output and log names, refer to the
/// working directory. Only already titled links are used, so nothing is fetched.
#[test]
fn bmcleaner_accepts_bare_file_names() {
    let dir = tree(&[]);
    let bookmarks = "# Links\n- [Example](https://example.test)\n";
    dir.child("in.md").write_str(bookmarks).unwrap();
    ocd(&dir)
        .args(["pkb", "bmcleaner", "in.md"])
        .assert()
        .success();
    dir.child("output.md").assert(bookmarks);
    dir.child("bmcleaner.log").assert("");
}

#[test]
fn bmcleaner_rejects_aliases_before_publishing_either_file() {
    let dir = tree(&[]);
    dir.child("in.md").write_str("original").unwrap();
    dir.child("nested").create_dir_all().unwrap();
    for (output, log, message) in [
        ("out.md", "nested/../in.md", "input and log"),
        ("out.md", "nested/../out.md", "output and log"),
    ] {
        ocd(&dir)
            .args(["pkb", "bmcleaner", "in.md", output, log])
            .assert()
            .code(1)
            .stderr(predicate::str::contains(message));
        dir.child("in.md").assert("original");
        dir.child("out.md").assert(predicate::path::missing());
    }
}

#[test]
fn unimplemented_subcommands_fail() {
    for subcommand in ["id3", "lphc", "lphs"] {
        ocd(&tree(&[]))
            .arg(subcommand)
            .assert()
            .code(1)
            .stderr("Error: This subcommand has not been implemented yet\n");
    }
}
