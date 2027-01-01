//! Shared MRN and TSS output contract.
use crate::common::{listing, ocd, tree};
use predicates::prelude::*;

#[test]
fn plan_detail_and_debug_stream_follow_the_same_levels() {
    for (command, file, rule, short, detail, debug) in [
        (
            "mrn",
            "A.txt",
            &["p '{X}' 'b'"][..],
            "rename ./A.txt to ./b.txt\n",
            "  rename\n    - ./A.txt\n    + ./b.txt\n",
            "florb matches:",
        ),
        (
            "tss",
            "20240229.jpg",
            &[][..],
            "move ./20240229.jpg to ./2024-02-29\n",
            "  move\n    * date source: Path\n    - ./20240229.jpg\n    > ./2024-02-29\n",
            "selected Path:",
        ),
    ] {
        let dir = tree(&[file]);
        let medium = format!("{short}\n1 action planned.\n");
        let high = format!("{}\nPlan:\n{detail}\n1 action planned.\n", "-".repeat(80));
        for (flags, expected, trace) in [
            (&["--silent", "-vvv"][..], "", false),
            (&[][..], short, false),
            (&["-v"][..], medium.as_str(), false),
            (&["-vv"][..], high.as_str(), false),
            (&["-vvv"][..], high.as_str(), true),
            (&["-vvvv"][..], high.as_str(), true),
        ] {
            let result = ocd(&dir)
                .args([command, "--dry-run"])
                .args(flags)
                .args(rule)
                .assert()
                .success()
                .stdout(expected.to_owned());
            if trace {
                result.stderr(predicate::str::contains(debug));
            } else {
                result.stderr("");
            }
        }
        assert_eq!(listing(&dir), [file]);
    }
}

#[test]
fn summaries_count_only_changes_and_empty_runs_skip_undo() {
    let dir = tree(&["A.txt", "B.txt", "c.txt"]);
    ocd(&dir)
        .args(["mrn", "-v", "--yes", "s l"])
        .assert()
        .success()
        .stdout(predicate::str::ends_with("\n\n2 actions planned.\n"));
    for (flags, expected) in [
        (&[][..], ""),
        (&["--silent"][..], ""),
        (&["-v"][..], "No changes planned.\n"),
        (&["-vv"][..], "No changes planned.\n"),
    ] {
        ocd(&dir)
            .args(["mrn", "--undo"])
            .args(flags)
            .arg("s l")
            .assert()
            .success()
            .stdout(expected)
            .stderr("");
    }
    assert_eq!(listing(&dir), ["a.txt", "b.txt", "c.txt"]);
}

#[test]
fn planning_errors_remain_visible_without_printing_a_plan() {
    for (command, file, rules, message) in [
        ("mrn", "a.txt", &["i text 0"][..], "invalid rules"),
        ("mrn", "a.txt", &["p '{X}' '{2}'"][..], "invalid rules"),
        ("tss", "20230229.jpg", &[][..], "invalid calendar date"),
    ] {
        let dir = tree(&[file]);
        for flags in [&["--silent"][..], &[], &["-vvv"]] {
            ocd(&dir)
                .args([command, "--yes"])
                .args(flags)
                .args(rules)
                .assert()
                .code(1)
                .stdout("")
                .stderr(predicate::str::contains("Error: ").and(predicate::str::contains(message)));
        }
        assert_eq!(listing(&dir), [file]);
    }
}

#[test]
fn silent_still_refuses_an_unsafe_plan() {
    let dir = tree(&["a.txt", "b.txt"]);
    ocd(&dir)
        .args(["mrn", "--silent", "--yes", "p '{X}' 'same'"])
        .assert()
        .code(1)
        .stdout("")
        .stderr(predicate::str::contains("unsafe plan"));
    assert_eq!(listing(&dir), ["a.txt", "b.txt"]);
}

#[test]
fn dry_run_overrides_execution_flags_for_both_commands() {
    for (command, file, rules) in [
        ("mrn", "A.txt", &["s l"][..]),
        ("tss", "20240229.jpg", &[][..]),
    ] {
        let dir = tree(&[file]);
        ocd(&dir)
            .args([command, "--dry-run", "-u", "--git", "--yes", "-v"])
            .args(rules)
            .assert()
            .success()
            .stdout(predicate::str::contains("1 action planned."))
            .stderr("");
        assert_eq!(listing(&dir), [file]);
    }
}

#[test]
fn executing_writes_nothing_to_stderr_when_output_is_piped() {
    for (command, file, rules, short, done) in [
        (
            "mrn",
            "A.txt",
            &["s l"][..],
            "rename ./A.txt to ./a.txt\n",
            &["a.txt"][..],
        ),
        (
            "tss",
            "20240229.jpg",
            &[][..],
            "move ./20240229.jpg to ./2024-02-29\n",
            &["2024-02-29/", "2024-02-29/20240229.jpg"][..],
        ),
    ] {
        let dir = tree(&[file]);
        ocd(&dir)
            .args([command, "--yes"])
            .args(rules)
            .assert()
            .success()
            .stdout(short)
            .stderr("");
        assert_eq!(listing(&dir), done);

        let dir = tree(&[file]);
        ocd(&dir)
            .args([command, "--silent", "--yes"])
            .args(rules)
            .assert()
            .success()
            .stdout("")
            .stderr("");
        assert_eq!(listing(&dir), done);
    }
}
