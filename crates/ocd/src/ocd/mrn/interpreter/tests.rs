use super::*;
use crate::ocd::mrn::parse_program;
use crate::ocd::options::Verbosity;
use std::collections::VecDeque;
use std::ops::RangeInclusive;
use std::path::Path;

#[derive(Default)]
struct Script {
    hashes: VecDeque<(&'static str, Result<String>)>,
    numbers: VecDeque<(RangeInclusive<usize>, usize)>,
    answers: VecDeque<(&'static str, Result<String>)>,
}

impl Effects for Script {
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
            .evaluate(&program, vec!["B.txt".into(), "A.txt".into()])
            .unwrap();
        assert_eq!(plan.actions[Path::new("A.txt")].path(), Path::new(a));
        assert_eq!(plan.actions[Path::new("B.txt")].path(), Path::new(b));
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
        plan.actions[Path::new("artistAlbumSong.mp3")].path(),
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
