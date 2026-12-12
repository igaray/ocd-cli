//! Tests that run whole rule programs over a list of paths and check the
//! resulting plan. Nothing here touches the filesystem.

use crate::ocd::mrn::apply_program;
use crate::ocd::mrn::parse_program;
use crate::ocd::options::Verbosity;
use crate::ocd::plan::Plan;
use std::path::PathBuf;

/// The renames that `rules` plans for `files`, as `(from, to)` in path order.
fn renames(rules: &str, files: &[&str]) -> Vec<(String, String)> {
    let program = parse_program(rules).unwrap();
    let mut plan = Plan::new().with_files(files.iter().map(PathBuf::from).collect());
    apply_program(Verbosity::Silent, &program, &mut plan).unwrap();
    plan.actions
        .iter()
        .map(|(src, action)| {
            let from = src.display().to_string();
            (from, action.path().display().to_string())
        })
        .collect()
}

fn pair(from: &str, to: &str) -> (String, String) {
    (from.to_string(), to.to_string())
}

#[test]
fn instructions_apply_in_order_and_keep_the_extension() {
    assert_eq!(
        renames("cl,rsu", &["dir/Hello World.TXT"]),
        [pair("dir/Hello World.TXT", "dir/hello_world.TXT")]
    );
    assert_eq!(
        renames("rsu,cu", &["Hello World.txt"]),
        [pair("Hello World.txt", "HELLO_WORLD.txt")]
    );
}

#[test]
fn files_whose_name_does_not_change_leave_the_plan() {
    let files = ["already_fine.md", "Needs Work.md"];
    assert_eq!(
        renames("rsu", &files),
        [pair("Needs Work.md", "Needs_Work.md")]
    );
    assert_eq!(renames("cl", &["lower.txt"]), []);
}

#[test]
fn an_empty_program_plans_nothing() {
    assert_eq!(renames("", &["Some File.txt"]), []);
}

#[test]
fn extension_instructions_change_only_the_extension() {
    assert_eq!(renames("ea 'mp3'", &["song"]), [pair("song", "song.mp3")]);
    assert_eq!(renames("ea 'mp3'", &["a.wav"]), [pair("a.wav", "a.mp3")]);
    assert_eq!(renames("er", &["a.tar.gz"]), [pair("a.tar.gz", "a.tar")]);
}

#[test]
fn insert_and_delete_work_on_the_name_without_the_extension() {
    assert_eq!(renames("i 0 'x-'", &["a.txt"]), [pair("a.txt", "x-a.txt")]);
    assert_eq!(
        renames("i end '-x'", &["a.txt"]),
        [pair("a.txt", "a-x.txt")]
    );
    assert_eq!(
        renames("d 0 2", &["abcd.txt"]),
        [pair("abcd.txt", "cd.txt")]
    );
}

#[test]
fn pattern_match_numbers_files_by_their_position_in_the_plan() {
    let files = ["b - second.txt", "a - first.txt"];
    assert_eq!(
        renames("p '{A} - {X}' '{sng} {2}'", &files),
        [
            pair("a - first.txt", "1 first.txt"),
            pair("b - second.txt", "2 second.txt")
        ]
    );
}

#[test]
fn invalid_rules_are_an_error_that_quotes_them() {
    let error = parse_program("zz").unwrap_err().to_string();
    assert_eq!(error, "invalid rules `zz`: InvalidToken");
}
