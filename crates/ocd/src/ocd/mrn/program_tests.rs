//! Tests that run whole rule programs over a list of paths and check the
//! resulting plan. Nothing here touches the filesystem.

use super::interpreter::{Interpreter, SystemEffects};
use crate::ocd::mrn::parse_program;
use crate::ocd::options::Verbosity;
use crate::ocd::output::Output;

use std::path::PathBuf;

/// The renames that `rules` plans for `files`, as `(from, to)` in path order.
fn renames(rules: &str, files: &[&str]) -> Vec<(String, String)> {
    let program = parse_program(rules).unwrap();
    let plan = Interpreter {
        output: &Output::new(Verbosity::Silent),
        effects: &mut SystemEffects::default(),
    }
    .evaluate(&program, files.iter().map(PathBuf::from).collect())
    .unwrap();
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
fn numbering_follows_source_order_even_after_names_change() {
    assert_eq!(
        renames(
            "r 'a' 'z',p '{X}' '{sng}-{1}'",
            &["b.txt", "a.txt", "a.txt"]
        ),
        [pair("a.txt", "1-z.txt"), pair("b.txt", "2-b.txt")]
    );
}

#[test]
fn casing_and_word_boundaries_preserve_the_extension() {
    for (rules, original, expected) in [
        ("s", "Hello.World!-X02", "Hello World X02"),
        ("s l", "Hello_World-Test", "hello_world-test"),
        ("s l n", "Hello_World-Test", "helloworldtest"),
        ("s t", "helloWorld___GOOD-bye", "Helloworld___Good-Bye"),
        ("s c", "HELLO__world", "hello__World"),
        ("s c n", "HTTP response-code", "httpResponseCode"),
        ("s t s", "XMLHttpRequest", "Xml Http Request"),
        ("s l u", ".S01E02", ".s_01_e_02"),
        ("s l d", "Rock & Roll", "rock-&-roll"),
        ("s i p", "Café_NOIR", "cAFÉ.noir"),
        (
            "s s",
            "a sEnTeNcE HaS mUlTiPlE wOrDs",
            "A sentence has multiple words",
        ),
        ("s,s l u", "Hello, World! (2024)", "hello_world_2024"),
        ("s l u,r u ' + ',s t", "HTTPFile", "Http + File"),
        ("s s s", "HELLO   WORLD", "Hello world"),
        ("s t n", "hello world", "HelloWorld"),
        ("s l d", "HelloWorld", "hello-world"),
        ("s l u", "HelloWorld", "hello_world"),
        ("s t s", "helloWorld", "Hello World"),
        ("s t s", "hello-world", "Hello World"),
        ("s t s", "hello_world", "Hello World"),
    ] {
        let file = format!("{original}.TXT");
        assert_eq!(
            renames(rules, &[&file]),
            [pair(&file, &format!("{expected}.TXT"))],
            "{rules}"
        );
    }
}

#[test]
fn instructions_apply_in_order_and_keep_the_extension() {
    assert_eq!(
        renames("s l,r s u", &["dir/Hello World.TXT"]),
        [pair("dir/Hello World.TXT", "dir/hello_world.TXT")]
    );
    assert_eq!(
        renames("r s u,s u", &["Hello World.txt"]),
        [pair("Hello World.txt", "HELLO_WORLD.txt")]
    );
}

#[test]
fn files_whose_name_does_not_change_leave_the_plan() {
    let files = ["already_fine.md", "Needs Work.md"];
    assert_eq!(
        renames("r s u", &files),
        [pair("Needs Work.md", "Needs_Work.md")]
    );
    assert_eq!(renames("s l", &["lower.txt"]), []);
}

#[test]
fn an_empty_program_plans_nothing() {
    assert_eq!(renames("", &["Some File.txt"]), []);
}

#[test]
fn extension_instructions_change_only_the_extension() {
    assert_eq!(renames("em 'mp3'", &["song"]), [pair("song", "song.mp3")]);
    assert_eq!(renames("em 'mp3'", &["a.wav"]), [pair("a.wav", "a.mp3")]);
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

/// The error of a program that must be refused for `file`.
fn refusal(rules: &str, file: &str) -> String {
    let program = parse_program(rules).unwrap();
    let error = Interpreter {
        output: &Output::new(Verbosity::Silent),
        effects: &mut SystemEffects::default(),
    }
    .evaluate(&program, vec![PathBuf::from(file)])
    .unwrap_err();
    error.to_string()
}

#[test]
fn a_new_name_cannot_leave_the_directory() {
    for (rules, name) in [
        ("r ' ' '/'", "a/b.txt"),
        ("i 0 '../'", "../a b.txt"),
        ("i 0 '/'", "/a b.txt"),
        ("r 'a b' '/tmp/zz'", "/tmp/zz.txt"),
        ("i end '/'", "a b/.txt"),
        ("em 'x/y'", "a b.x/y"),
        ("er,r 'a b' '..'", ".."),
        ("er,r 'a b' '.'", "."),
    ] {
        assert_eq!(
            refusal(rules, "sub/a b.txt"),
            format!("sub/a b.txt: `{name}` is not a plain file name"),
            "{rules}"
        );
    }
}

#[test]
fn a_new_name_cannot_have_an_empty_stem() {
    assert_eq!(
        refusal("d 0 end", "sub/a b.txt"),
        "sub/a b.txt: the new name `.txt` has no stem"
    );
}

/// Only the name that the whole program gives is checked.
#[test]
fn a_name_may_be_invalid_between_two_instructions() {
    assert_eq!(
        renames("d 0 end,i 0 'x'", &["sub/a b.txt"]),
        [pair("sub/a b.txt", "sub/x.txt")]
    );
    assert_eq!(
        renames("r ' ' '/',r '/' '-'", &["sub/a b.txt"]),
        [pair("sub/a b.txt", "sub/a-b.txt")]
    );
}

/// Issue #33: text after a period in the new stem was taken for an extension
/// and replaced by the old one.
#[test]
fn periods_in_a_new_name_stay_in_the_name() {
    assert_eq!(
        renames("d 0 10", &["2005 Jaio.Musika.Hil 11 Breyten.txt"]),
        [pair(
            "2005 Jaio.Musika.Hil 11 Breyten.txt",
            "Musika.Hil 11 Breyten.txt"
        )]
    );
    assert_eq!(
        renames("r ' ' '.'", &["sub/a b c.txt", "sub/d e"]),
        [
            pair("sub/a b c.txt", "sub/a.b.c.txt"),
            pair("sub/d e", "sub/d.e")
        ]
    );
    assert_eq!(
        renames("i end '.v2'", &["a.txt"]),
        [pair("a.txt", "a.v2.txt")]
    );
}

/// The extension is split off once, before the first instruction.
#[test]
fn the_extension_is_the_one_the_file_started_with() {
    assert_eq!(
        renames("er,s u", &["a.tar.gz"]),
        [pair("a.tar.gz", "A.TAR")]
    );
    assert_eq!(
        renames("r '.' '_',em 'zip'", &["a.tar.gz"]),
        [pair("a.tar.gz", "a_tar.zip")]
    );
    assert_eq!(renames("em ''", &["a.txt"]), [pair("a.txt", "a")]);
}

#[test]
fn ordinary_punctuation_in_a_new_name_stays_allowed() {
    assert_eq!(
        renames("r ' ' '-'", &["sub/a b.txt"]),
        [pair("sub/a b.txt", "sub/a-b.txt")]
    );
    assert_eq!(
        renames("i 0 '~$ '", &["sub/a.txt"]),
        [pair("sub/a.txt", "sub/~$ a.txt")]
    );
}

/// `p 'foo' 'bar'` used to rename every file to `bar`.
#[test]
fn a_pattern_renames_only_the_files_it_matches() {
    assert_eq!(
        renames("p 'foo' 'bar'", &["alpha.txt", "foo.txt", "food.txt"]),
        [pair("foo.txt", "bar.txt")]
    );
    assert_eq!(
        renames("p '{A} {N}' '{2} {1}'", &["track 7.mp3", "cover.jpg"]),
        [pair("track 7.mp3", "7 track.mp3")]
    );
}

/// Later instructions still apply to a file that a pattern did not match.
#[test]
fn an_unmatched_pattern_does_not_stop_the_program() {
    assert_eq!(
        renames("p 'foo' 'bar',s u", &["alpha.txt", "foo.txt"]),
        [pair("alpha.txt", "ALPHA.txt"), pair("foo.txt", "BAR.txt")]
    );
}

#[test]
fn invalid_rules_are_an_error() {
    let diagnostic = parse_program("zz").unwrap_err();
    assert_eq!(diagnostic.message, "expected an instruction, found `zz`");
}

/// A position past the end of a name is the end of that name, so one rule
/// can give different kinds of result for names of different length.
#[test]
fn positions_past_the_end_of_a_name_are_its_end() {
    assert_eq!(
        renames("i 3 '-'", &["ab.mp3", "song.mp3"]),
        [pair("ab.mp3", "ab-.mp3"), pair("song.mp3", "son-g.mp3")]
    );
    assert_eq!(
        renames("d 2 4", &["ab.mp3", "song.mp3"]),
        [pair("song.mp3", "so.mp3")]
    );
    assert_eq!(
        renames("d 3 end", &["ab.mp3", "song.mp3"]),
        [pair("song.mp3", "son.mp3")]
    );
}

#[test]
fn sequences_count_identity_matches_but_not_skips() {
    assert_eq!(
        renames("p '{N}' '{sng}'", &["1.txt", "1skip.txt", "5.txt"]),
        [pair("5.txt", "2.txt")]
    );
}

#[test]
fn generators_share_a_match_index_and_each_pattern_restarts() {
    assert_eq!(
        renames(
            "p '{N}' '{sng}-{sng10+5}',p '{X}' '{sng}-{1}'",
            &["1", "2a", "3"]
        ),
        [pair("1", "1-1-10"), pair("2a", "2-2a"), pair("3", "3-2-15")]
    );
}
