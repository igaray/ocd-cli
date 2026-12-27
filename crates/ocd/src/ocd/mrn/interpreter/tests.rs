use super::*;
use crate::ocd::mrn::parse_program;
use crate::ocd::options::Verbosity;
use std::collections::VecDeque;
use std::ops::RangeInclusive;
use std::path::Path;

#[derive(Default)]
struct Script {
    exif: VecDeque<(&'static str, Option<chrono::NaiveDate>)>,
    filesystem: VecDeque<(&'static str, Option<chrono::NaiveDate>)>,
    hashes: VecDeque<(&'static str, Result<String>)>,
    numbers: VecDeque<(RangeInclusive<usize>, usize)>,
    answers: VecDeque<(&'static str, Result<String>)>,
}

impl Effects for Script {
    fn exif_date(&mut self, source: &Path) -> Option<chrono::NaiveDate> {
        let (expected, day) = self.exif.pop_front().expect("unexpected EXIF lookup");
        assert_eq!(source, Path::new(expected));
        day
    }
    fn filesystem_date(&mut self, source: &Path) -> Option<chrono::NaiveDate> {
        let (expected, day) = self
            .filesystem
            .pop_front()
            .expect("unexpected filesystem lookup");
        assert_eq!(source, Path::new(expected));
        day
    }

    fn sha256(&mut self, source: &Path) -> Result<String> {
        let (expected, value) = self.hashes.pop_front().expect("unexpected hash");
        anyhow::ensure!(
            source == Path::new(expected),
            "unexpected source {source:?}"
        );
        value
    }

    fn random(&mut self, range: RangeInclusive<usize>) -> usize {
        let (expected, value) = self.numbers.pop_front().expect("unexpected random draw");
        assert_eq!(range, expected);
        assert!(range.contains(&value));
        value
    }

    fn reorder_input(&mut self, name: &str, _: &str) -> Result<String> {
        let (expected, value) = self.answers.pop_front().expect("unexpected reorder");
        anyhow::ensure!(name == expected, "unexpected stem {name}");
        value
    }
}

fn evaluate(script: &mut Script, rules: &str, files: &[&str]) -> Result<Plan> {
    Interpreter {
        output: &Output::new(Verbosity::Silent),
        effects: script,
    }
    .evaluate(
        &parse_program(rules).unwrap(),
        files.iter().map(PathBuf::from).collect(),
    )
}

#[test]
fn digest_is_lazy_and_local_to_each_source_and_evaluation() {
    let mut script = Script {
        hashes: [
            ("A.txt", Ok("a".into())),
            ("B.txt", Ok("b".into())),
            ("A.txt", Ok("c".into())),
            ("B.txt", Ok("d".into())),
        ]
        .into(),
        ..Script::default()
    };
    let program = parse_program("s l,p '{X}' '{sha}{sha}',p '{X}' '{1}-{sha}'").unwrap();
    let mut interpreter = Interpreter {
        output: &Output::new(Verbosity::Silent),
        effects: &mut script,
    };
    for (a, b) in [("aa-a.txt", "bb-b.txt"), ("cc-c.txt", "dd-d.txt")] {
        let plan = interpreter
            .evaluate(&program, vec!["A.txt".into(), "B.txt".into()])
            .unwrap();
        assert_eq!(plan.changes[Path::new("A.txt")].destination, Path::new(a));
        assert_eq!(plan.changes[Path::new("B.txt")].destination, Path::new(b));
    }
    assert!(script.hashes.is_empty());
}

#[test]
fn nonmatches_skip_effects_and_reorder_uses_the_current_stem() {
    let mut script = Script {
        answers: [("Artist Album Song", Ok("3 1".into()))].into(),
        numbers: [(1..=100, 42)].into(),
        ..Script::default()
    };
    let plan = evaluate(
        &mut script,
        "s t s,o,p '{N}' '{sha}{rng}',s l u,p '{X}' '{rng1-100,3}-{1}'",
        &["artistAlbumSong.mp3"],
    )
    .unwrap();
    assert_eq!(
        plan.changes[Path::new("artistAlbumSong.mp3")].destination,
        Path::new("042-song_artist.mp3")
    );
}

#[test]
fn hash_failure_stops_before_subsequent_instructions() {
    let mut script = Script {
        hashes: [
            ("a", Ok("first".into())),
            ("b", Err(anyhow::anyhow!("read failed"))),
        ]
        .into(),
        ..Script::default()
    };
    let error = evaluate(&mut script, "p '{X}' '{sha}',o", &["a", "b", "c"]).unwrap_err();
    assert_eq!(error.to_string(), "read failed");
}

#[test]
fn prompts_follow_instruction_order_and_stop_on_failure() {
    let mut script = Script {
        answers: [
            ("a b", Ok("2 1".into())),
            ("c d", Ok("2 1".into())),
            ("b a", Err(anyhow::anyhow!("input closed"))),
        ]
        .into(),
        ..Script::default()
    };
    let error = evaluate(&mut script, "o,o", &["a b", "c d"]).unwrap_err();
    assert_eq!(error.to_string(), "input closed");
}

#[test]
fn executing_a_plan_does_not_repeat_effects() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("track.txt");
    std::fs::write(&source, "track").unwrap();
    let mut script = Script {
        numbers: [(1..=100, 7)].into(),
        ..Script::default()
    };
    let plan = evaluate(
        &mut script,
        "p '{X}' '{rng,3}-{1}'",
        &[source.to_str().unwrap()],
    )
    .unwrap();
    let destination = dir.path().join("007-track.txt");
    assert_eq!(plan.changes[&source].destination, destination);
    assert!(script.numbers.is_empty());
    plan.execute(&mut crate::ocd::journal::Journal::default())
        .unwrap();
    assert_eq!(std::fs::read_to_string(destination).unwrap(), "track");
}
