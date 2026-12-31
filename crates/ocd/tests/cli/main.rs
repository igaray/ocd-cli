//! Command-line tests: each runs the built `ocd` binary in a temporary directory.
//! One test binary, so the shared fixtures in `common` are compiled once.

// Tests may panic: a failed `unwrap` is a failed test. The workspace lints
// exempt `#[test]` functions but not the helper functions of an integration
// test, so this file opts out as a whole.
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    reason = "test code"
)]

mod collisions;
mod common;
mod git;
mod history;
mod mrn;
mod ordering;
mod output;
mod pkb;
mod readme;
mod selection;
mod tss;
mod undo;
