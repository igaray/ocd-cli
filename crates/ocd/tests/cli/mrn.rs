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
            .stderr(predicate::str::starts_with("Error: invalid rules: "));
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

/// Text in a match pattern is literal: `+` used to be read as a regular
/// expression, so this pattern renamed `aab` and not `a+b`.
#[test]
fn match_pattern_text_is_literal() {
    let dir = tree(&["a+b.txt", "aab.txt", "c{1}.txt"]);
    ocd(&dir)
        .args(["mrn", "--yes", "p 'a+b' 'plus',p 'c{{1}}' 'brace'"])
        .assert()
        .success();
    assert_eq!(listing(&dir), ["aab.txt", "brace.txt", "plus.txt"]);
}

#[test]
fn invalid_date_florb_aborts_before_any_rename() {
    let files = ["IMG_20240229.jpg", "IMG_20241301.jpg"];
    let dir = tree(&files);
    ocd(&dir)
        .args(["mrn", "--yes", "p 'IMG_{D}' 'photo-{1}'"])
        .assert()
        .failure()
        .stderr(
            predicate::str::contains("IMG_20241301.jpg")
                .and(predicate::str::contains("invalid calendar date '20241301'")),
        );
    assert_eq!(listing(&dir), files);
}

/// The numeric form never matched, and a second `{D}` was an error.
#[test]
fn date_florbs_match_numeric_dates() {
    let dir = tree(&["20240229 to 1 mar 2024 Trip.txt", "holiday 2024-02-29.txt"]);
    ocd(&dir)
        .args(["mrn", "--yes", "p '{D} to {D} {X}' '{3} {1} {2}'"])
        .assert()
        .success();
    assert_eq!(
        listing(&dir),
        ["Trip 2024-02-29 2024-03-01.txt", "holiday 2024-02-29.txt"]
    );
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

/// Puts a `sha256sum` that runs `script` on the `PATH` of the returned command.
#[cfg(unix)]
fn with_sha256sum(dir: &assert_fs::TempDir, script: &str) -> assert_cmd::Command {
    use std::os::unix::fs::PermissionsExt;
    let bin = dir.child(".bin");
    bin.create_dir_all().unwrap();
    let stub = bin.child("sha256sum");
    stub.write_str(&format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(stub.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut command = ocd(dir);
    command.env("PATH", bin.path());
    command
}

#[cfg(unix)]
#[test]
fn sha_generator_names_the_file_after_its_digest() {
    let dir = tree(&["a.txt"]);
    let digest = "0123456789abcdef".repeat(4);
    with_sha256sum(&dir, &format!("echo \"{digest}  $1\""))
        .args(["mrn", "--yes", "p '{X}' '{sha}'"])
        .assert()
        .success();
    dir.child(format!("{digest}.txt"))
        .assert(predicate::path::exists());
}

/// This used to be ignored: the digest was left out of the new name.
#[cfg(unix)]
#[test]
fn a_failing_sha256sum_is_an_error() {
    let dir = tree(&["a.txt"]);
    with_sha256sum(&dir, "echo 'cannot read' >&2; exit 3")
        .args(["mrn", "--yes", "p '{X}' 'x{sha}'"])
        .assert()
        .code(1)
        .stderr("Error: `sha256sum ./a.txt` failed (exit status: 3): cannot read\n");
    dir.child("a.txt").assert(predicate::path::exists());
}

#[test]
fn a_missing_sha256sum_is_an_error() {
    let dir = tree(&["a.txt"]);
    ocd(&dir)
        .env("PATH", dir.path())
        .args(["mrn", "--yes", "p '{X}' '{sha}'"])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with(
            "Error: failed to run `sha256sum`; ensure it is on PATH: ",
        ));
}

/// Issue #33.
#[test]
fn periods_in_a_new_name_stay_in_the_name() {
    let dir = tree(&["Jaio.Musika 11.txt", "a b"]);
    ocd(&dir)
        .args(["mrn", "--yes", "r ' ' '.'"])
        .assert()
        .success();
    assert_eq!(listing(&dir), ["Jaio.Musika.11.txt", "a.b"]);
}

/// A pattern used to rename the files it did not match as well.
#[test]
fn a_pattern_leaves_the_files_it_does_not_match_alone() {
    let dir = tree(&["alpha.txt", "foo.txt"]);
    ocd(&dir)
        .args(["mrn", "--yes", "p 'foo' 'bar'"])
        .assert()
        .success()
        .stderr("");
    assert_eq!(listing(&dir), ["alpha.txt", "bar.txt"]);
}

/// Leading zeros were dropped (`S1E07`), and `.`, `(` and `)` were an error.
#[test]
fn replace_pattern_text_is_literal() {
    let dir = tree(&["7.txt", "a b.txt"]);
    ocd(&dir)
        .args([
            "mrn",
            "--yes",
            "p '{N}' 'S01E0{1}',p '{A} {A}' '{2}.{1} ({{x}})'",
        ])
        .assert()
        .success();
    assert_eq!(listing(&dir), ["S01E07.txt", "b.a ({x}).txt"]);
}

/// The end of a random range is included: this range has one number.
#[test]
fn random_range_includes_its_end() {
    let dir = tree(&["a.txt"]);
    ocd(&dir)
        .args(["mrn", "--yes", "p '{A}' '{1}{rng5-5,2}'"])
        .assert()
        .success();
    assert_eq!(listing(&dir), ["a05.txt"]);
}

/// Positions were bytes, so these rules panicked on `ñ`, and `d 3 end`
/// panicked on a name shorter than 3.
#[test]
fn insert_and_delete_count_characters() {
    let dir = tree(&["ñandú.txt", "ab.txt"]);
    ocd(&dir)
        .args(["mrn", "--yes", "d 3 end,i 1 '-'"])
        .assert()
        .success();
    assert_eq!(listing(&dir), ["a-b.txt", "ñ-an.txt"]);
}

/// The report that `rules` are refused with. The rules are read before any
/// file is listed, so the directory need not exist.
fn refusal(rules: &str) -> String {
    let dir = tree(&["One File.txt"]);
    let output = ocd(&dir)
        .args(["mrn", "--yes", "--dir", "missing", rules])
        .assert()
        .code(1)
        .get_output()
        .clone();
    assert_eq!(listing(&dir), ["One File.txt"]);
    String::from_utf8(output.stderr).unwrap()
}

/// Issue #19: this used to be `Error: User { error: InvalidToken }`.
#[test]
fn invalid_rules_are_reported_like_a_compiler_does() {
    assert_eq!(
        refusal("cl,i 0 text"),
        "Error: invalid rules: expected text in single quotes, found `text`
   ╭─[ rules:1:8 ]
   │
 1 │ cl,i 0 text
   │        ──┬─
   │          ╰─── expected text in single quotes
   │
   │ Help: text is written in single quotes: 'text'
───╯
"
    );
}

/// Standard error is not a terminal here, so the report has no colors.
#[test]
fn a_report_that_is_not_for_a_terminal_has_no_colors() {
    assert!(!refusal("zz").contains('\u{1b}'));
}

#[test]
fn an_invalid_pattern_is_reported_inside_its_rule() {
    assert_eq!(
        refusal("cl,p '{A} {Q}' '{1}'"),
        "Error: invalid rules: invalid match pattern: unknown florb `{Q}`
   ╭─[ rules:1:11 ]
   │
 1 │ cl,p '{A} {Q}' '{1}'
   │           ─┬─
   │            ╰─── not a florb
   │
   │ Help: the florbs are {A}, {N}, {X} and {D}
───╯
"
    );
    let report = refusal("p '{A}' 'x{2}y'");
    assert!(report.starts_with("Error: invalid rules: invalid replace pattern: no florb `{2}`\n"));
    assert!(report.contains("the match pattern has 1 florb\n"));
}

/// Each of these used to be accepted, to panic, or to be `InvalidToken`.
#[test]
fn every_kind_of_invalid_rule_is_refused_with_its_reason() {
    for (rules, message) in [
        ("zz", "expected an instruction, found `zz`"),
        ("i text 0", "expected a number or `end`, found `text`"),
        ("i 0", "the rules end too early"),
        ("cl cu", "expected a comma, found `cu`"),
        ("cl;cu", "cannot read `;`"),
        ("i 0 'open", "text has no closing quote"),
        ("d 4 2", "the delete range starts after its end"),
        ("p '' 'x'", "invalid match pattern: the pattern is empty"),
        ("p '{N' 'x'", "invalid match pattern: `{` has no `}`"),
        (
            "p '{X}' ''",
            "invalid replace pattern: the pattern is empty",
        ),
        ("p '{X}' '{0}'", "invalid replace pattern: no florb `{0}`"),
        (
            "p '{X}' '{rng0}'",
            "invalid replace pattern: cannot read `{rng0}`",
        ),
        (
            "p '{X}' '{sng,256}'",
            "invalid replace pattern: cannot read `{sng,256}`",
        ),
    ] {
        let report = refusal(rules);
        assert!(
            report.starts_with(&format!("Error: invalid rules: {message}\n")),
            "`{rules}`: {report}"
        );
    }
}
