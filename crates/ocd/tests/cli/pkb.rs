//! Command-line behavior of `ocd pkb bmcleaner` and of the unimplemented subcommands.

use crate::common::ocd;
use crate::common::tree;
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
        .stderr(predicate::str::starts_with("Error: "));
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
