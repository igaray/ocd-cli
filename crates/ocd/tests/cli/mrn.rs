//! Command-line behavior of `ocd mrn`, pinned before refactoring.
//! Tests marked CURRENT BEHAVIOR record output that is questionable but must
//! change only on purpose.

use crate::common::listing;
use crate::common::ocd;
use crate::common::tree;
use assert_fs::prelude::*;
use predicates::prelude::*;

#[test]
fn dry_run_prints_the_plan_and_changes_nothing() {
    let dir = tree(&["Hello World.TXT", "b_file.md", "sub/Inner File.txt"]);
    let expected = "rename ./Hello World.TXT to ./hello_world.TXT\n";
    ocd(&dir)
        .args(["mrn", "--noui", "--dry-run", "s l,r s u"])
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
        .args(["mrn", "--noui", "--yes", "s l,r s u"])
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
        .args(["mrn", "--noui", "--yes", "--recurse", "r s u"])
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
        .args(["mrn", "--noui", "--yes", "--mode", "directories", "r s u"])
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
        .args([
            "mrn",
            "--noui",
            "--yes",
            "--recurse",
            "--mode",
            "directories",
            "r s u",
        ])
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
        .args(["mrn", "--noui", "--yes", "r s u", "*.md"])
        .assert()
        .success();
    assert_eq!(listing(&dir), ["A One.txt", "A_Two.md"]);
}

#[test]
fn dir_option_selects_the_directory() {
    let dir = tree(&["Outer File.txt", "inner/Inner File.txt"]);
    let expected = "rename inner/Inner File.txt to inner/Inner_File.txt\n";
    ocd(&dir)
        .args(["mrn", "--noui", "--yes", "--dir", "inner", "r s u"])
        .assert()
        .success()
        .stdout(expected);
    assert_eq!(
        listing(&dir),
        ["Outer File.txt", "inner/", "inner/Inner_File.txt"]
    );
}

#[test]
fn silent_renames_without_output() {
    let dir = tree(&["One File.txt"]);
    ocd(&dir)
        .args(["mrn", "--noui", "--yes", "--silent", "r s u"])
        .assert()
        .success()
        .stdout("")
        .stderr("");
    assert_eq!(listing(&dir), ["One_File.txt"]);
}

/// CURRENT BEHAVIOR: the error quotes the rules but not the position of the
/// invalid token.
#[test]
fn invalid_rules_fail_without_touching_files() {
    let dir = tree(&["One File.txt"]);
    for rules in ["zz", "p \"a\" \"b\""] {
        ocd(&dir)
            .args(["mrn", "--noui", "--yes", rules])
            .assert()
            .code(1)
            .stdout("")
            .stderr(predicate::str::starts_with("Error: invalid rules: "));
    }
    assert_eq!(listing(&dir), ["One File.txt"]);
}

#[test]
fn missing_directory_is_an_error() {
    let dir = tree(&[]);
    ocd(&dir)
        .args(["mrn", "--noui", "--yes", "--dir", "missing", "r s u"])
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
        .args([
            "mrn",
            "--noui",
            "--yes",
            "p 'a+b' 'plus',p 'c{{1}}' 'brace'",
        ])
        .assert()
        .success();
    assert_eq!(listing(&dir), ["aab.txt", "brace.txt", "plus.txt"]);
}

#[test]
fn invalid_date_florb_aborts_before_any_rename() {
    let files = ["IMG_20240229.jpg", "IMG_20241301.jpg"];
    let dir = tree(&files);
    ocd(&dir)
        .args(["mrn", "--noui", "--yes", "p 'IMG_{D}' 'photo-{1}'"])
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
        .args(["mrn", "--noui", "--yes", "p '{D} to {D} {X}' '{3} {1} {2}'"])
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
        .args(["mrn", "--noui", "--yes", "r s u", "["])
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with(
            "Error: invalid glob pattern `./[`: ",
        ));
}

#[test]
fn sha_generator_streams_original_contents_without_an_executable() {
    let dir = tree(&[]);
    dir.child("A.txt").write_str("abc").unwrap();
    ocd(&dir)
        .env("PATH", dir.path())
        .args(["mrn", "--noui", "--yes", "s l,p '{X}' '{sha}'"])
        .assert()
        .success();
    dir.child("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad.txt")
        .assert("abc");
}

#[test]
fn hashing_a_directory_fails_before_execution() {
    let dir = tree(&["a.txt"]);
    dir.child("z").create_dir_all().unwrap();
    ocd(&dir)
        .args([
            "mrn",
            "--noui",
            "--mode",
            "all",
            "--yes",
            "--silent",
            "--undo",
            "p '{X}' '{sha}'",
        ])
        .assert()
        .code(1)
        .stdout("")
        .stderr(predicate::str::contains("./z"));
    assert_eq!(listing(&dir), ["a.txt", "z/"]);
}

/// Issue #33.
#[test]
fn periods_in_a_new_name_stay_in_the_name() {
    let dir = tree(&["Jaio.Musika 11.txt", "a b"]);
    ocd(&dir)
        .args(["mrn", "--noui", "--yes", "r ' ' '.'"])
        .assert()
        .success();
    assert_eq!(listing(&dir), ["Jaio.Musika.11.txt", "a.b"]);
}

/// A pattern used to rename the files it did not match as well.
#[test]
fn a_pattern_leaves_the_files_it_does_not_match_alone() {
    let dir = tree(&["alpha.txt", "foo.txt"]);
    ocd(&dir)
        .args(["mrn", "--noui", "--yes", "p 'foo' 'bar'"])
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
            "--noui",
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
        .args(["mrn", "--noui", "--yes", "p '{A}' '{1}{rng5-5,2}'"])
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
        .args(["mrn", "--noui", "--yes", "d 3 end,i 1 '-'"])
        .assert()
        .success();
    assert_eq!(listing(&dir), ["a-b.txt", "ñ-an.txt"]);
}

/// The report that `rules` are refused with. The rules are read before any
/// file is listed, so the directory need not exist.
fn refusal(rules: &str) -> String {
    let dir = tree(&["One File.txt"]);
    let output = ocd(&dir)
        .args(["mrn", "--noui", "--yes", "--dir", "missing", rules])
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
        refusal("er,i 0 text"),
        "Error: invalid rules: expected text in single quotes, found `text`
   ╭─[ rules:1:8 ]
   │
 1 │ er,i 0 text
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
        refusal("er,p '{A} {Q}' '{1}'"),
        "Error: invalid rules: invalid match pattern: unknown florb `{Q}`
   ╭─[ rules:1:11 ]
   │
 1 │ er,p '{A} {Q}' '{1}'
   │           ─┬─
   │            ╰─── not a florb
   │
   │ Help: the florbs are {A}, {N}, {T}, {X} and {D}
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
        ("er em", "expected a comma, found `em`"),
        ("er;em", "cannot read `;`"),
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

#[test]
fn both_batch_modes_reject_removed_reorder_before_discovery_but_not_literal_o() {
    let dir = tree(&["a.txt"]);
    for mode in ["--noui", "--batch"] {
        for rules in ["o", "s l,o", "p '{X}' '{sha}',o,s u"] {
            ocd(&dir)
                .args([
                    "mrn",
                    mode,
                    "--silent",
                    "--yes",
                    "--dry-run",
                    "--dir",
                    "missing",
                    rules,
                ])
                .assert()
                .code(1)
                .stdout("")
                .stderr(predicates::str::contains("expected an instruction"));
        }
    }
    ocd(&dir)
        .args(["mrn", "--noui", "--yes", "i end 'o'"])
        .assert()
        .success();
    assert_eq!(listing(&dir), ["ao.txt"]);
}

#[test]
fn date_sort_glob_reruns_are_empty_and_renames_stay_in_place() {
    let dir = tree(&["2024-02-29/20240229.JPG"]);
    for root in [".", "./"] {
        ocd(&dir)
            .args([
                "mrn", "--noui", "--dir", root, "--yes", "--undo", "tss p", "**/*.JPG",
            ])
            .assert()
            .success()
            .stdout("");
        assert_eq!(listing(&dir), ["2024-02-29/", "2024-02-29/20240229.JPG"]);
    }
    ocd(&dir)
        .args(["mrn", "--noui", "--dry-run", "tss p,em 'jpg'", "**/*.JPG"])
        .assert()
        .success()
        .stdout("rename 2024-02-29/20240229.JPG to 2024-02-29/20240229.jpg\n");
}

#[test]
fn date_sort_rejects_directory_modes_before_discovery() {
    let dir = tree(&[]);
    for mode in ["directories", "all"] {
        ocd(&dir)
            .args([
                "mrn",
                "--noui",
                "--dir",
                "missing",
                "--mode",
                mode,
                "--dry-run",
                "s l,tss e",
            ])
            .assert()
            .code(1)
            .stdout("")
            .stderr("Error: date sorting (`tss`) requires --mode files\n");
    }
}

#[test]
fn date_sort_keeps_undated_files_in_the_program_and_numbers_across_folders() {
    let dir = tree(&["20240229.txt", "20240301.txt", "MISSING.txt"]);
    ocd(&dir)
        .args(["mrn", "--noui", "--yes", "s l,tss p,p '{X}' '{sng}-{1}'"])
        .assert()
        .success();
    assert_eq!(
        listing(&dir),
        [
            "2024-02-29/",
            "2024-02-29/1-20240229.txt",
            "2024-03-01/",
            "2024-03-01/2-20240301.txt",
            "3-missing.txt"
        ]
    );
}

#[test]
fn date_sort_uses_the_stem_at_its_position_without_reordering() {
    let dir = tree(&["20240229 Holiday.jpg"]);
    ocd(&dir)
        .args(["mrn", "--noui", "--dry-run", "d 0 9,tss p"])
        .assert()
        .success()
        .stdout("rename ./20240229 Holiday.jpg to ./Holiday.jpg\n");
    ocd(&dir)
        .args(["mrn", "--noui", "--dry-run", "tss p,d 0 9,tss p,s l"])
        .assert()
        .success()
        .stdout("move and rename ./20240229 Holiday.jpg to ./2024-02-29/holiday.jpg\n");
    ocd(&dir)
        .args([
            "mrn",
            "--noui",
            "--dry-run",
            "tss p,d 0 9,i 0 '20240315 ',tss p,d 0 9",
        ])
        .assert()
        .success()
        .stdout("move and rename ./20240229 Holiday.jpg to ./2024-03-15/Holiday.jpg\n");
}

#[test]
fn redirected_input_never_silently_applies_a_prefilled_program() {
    let dir = tree(&["My File.txt"]);
    ocd(&dir)
        .args(["mrn", "--yes", "s l u"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("--noui"));
    ocd(&dir)
        .args(["mrn", "--batch", "--dry-run", "s l u"])
        .assert()
        .success()
        .stdout(predicates::str::contains("my_file.txt"));
    assert_eq!(listing(&dir), ["My File.txt"]);
}

#[test]
fn dotted_directories_use_the_whole_basename() {
    let dir = tree(&["Cap. 1/keep.txt", "Season.01/keep.txt"]);
    ocd(&dir)
        .args([
            "mrn",
            "--noui",
            "--yes",
            "--mode",
            "directories",
            "r p '',i end ' Done'",
        ])
        .assert()
        .success();
    assert_eq!(
        listing(&dir),
        [
            "Cap 1 Done/",
            "Cap 1 Done/keep.txt",
            "Season01 Done/",
            "Season01 Done/keep.txt"
        ]
    );
}

#[test]
fn extension_rules_skip_directories_in_mixed_collections() {
    for (rule, file) in [("s l,er", "clip"), ("s l,em 'mp4'", "clip.mp4")] {
        let dir = tree(&["My.Favorite.Show/keep.txt", "Clip.MKV"]);
        ocd(&dir)
            .args(["mrn", "--noui", "--yes", "--mode", "all", rule])
            .assert()
            .success();
        assert_eq!(
            listing(&dir),
            [file, "my.favorite.show/", "my.favorite.show/keep.txt"]
        );
    }
}
