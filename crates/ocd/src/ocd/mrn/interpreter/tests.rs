use super::*;
use crate::ocd::mrn::parse_program;
use crate::ocd::mrn::program::ReplaceArg;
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

fn dated_plan(script: &mut Script, instructions: Vec<Instruction>, files: &[&str]) -> Result<Plan> {
    Interpreter {
        output: &Output::new(Verbosity::Silent),
        effects: script,
    }
    .evaluate_at(
        Path::new("photos"),
        &Program::new(instructions),
        files.iter().map(PathBuf::from).collect(),
        Dates::default(),
    )
}

#[test]
fn date_sort_relocates_once_under_root_and_skips_undated_and_sorted_files() {
    let day = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
    let mut script = Script {
        exif: [
            ("photos/in/a.jpg", Some(day)),
            ("photos/b.jpg", None),
            ("photos/2024-02-29/c.jpg", Some(day)),
        ]
        .into(),
        ..Script::default()
    };
    let plan = dated_plan(
        &mut script,
        vec![Instruction::DateSort(vec![DateSource::Exif])],
        &["photos/in/a.jpg", "photos/b.jpg", "photos/2024-02-29/c.jpg"],
    )
    .unwrap();
    assert_eq!(plan.changes.len(), 1);
    let change = &plan.changes[Path::new("photos/in/a.jpg")];
    assert_eq!(change.destination, Path::new("photos/2024-02-29/a.jpg"));
    assert_eq!(change.date_source, Some(DateSource::Exif));
}

#[test]
fn date_sort_observes_rewritten_text_and_keeps_the_last_successful_directory() {
    let rules = vec![
        Instruction::DateSort(vec![DateSource::Path]),
        Instruction::Replace {
            pattern: ReplaceArg::Text("20240101".into()),
            replace: ReplaceArg::Text("20240229".into()),
        },
        Instruction::DateSort(vec![DateSource::Path]),
        Instruction::DateSort(vec![DateSource::Exif]),
        Instruction::ExtensionModify("jpg".into()),
    ];
    let source = "photos/sub/20240101.JPG";
    let mut script = Script {
        exif: [(source, None)].into(),
        ..Script::default()
    };
    let plan = dated_plan(&mut script, rules, &[source]).unwrap();
    let change = &plan.changes[Path::new(source)];
    assert_eq!(
        change.destination,
        Path::new("photos/2024-02-29/20240229.jpg")
    );
    assert_eq!(change.date_source, Some(DateSource::Path));
}

#[test]
fn physical_hits_and_misses_are_shared_with_ordering_but_not_future_runs() {
    let source = "photos/old.jpg";
    let day = NaiveDate::from_ymd_opt(2021, 3, 15).unwrap();
    let sources = vec![DateSource::Exif, DateSource::Filesystem];
    let mut script = Script {
        exif: [(source, None), (source, Some(day))].into(),
        filesystem: [(source, Some(day))].into(),
        ..Script::default()
    };
    let mut interpreter = Interpreter {
        output: &Output::new(Verbosity::Silent),
        effects: &mut script,
    };
    let mut dates = Dates::default();
    assert_eq!(
        dates
            .find(&mut interpreter, Path::new(source), &sources, None, None)
            .unwrap(),
        Some((DateSource::Filesystem, day))
    );
    let program = Program::new(vec![
        Instruction::ExtensionModify("png".into()),
        Instruction::DateSort(sources),
    ]);
    for (cache, expected) in [
        (dates, DateSource::Filesystem),
        (Dates::default(), DateSource::Exif),
    ] {
        let plan = interpreter
            .evaluate_at(Path::new("photos"), &program, vec![source.into()], cache)
            .unwrap();
        let change = &plan.changes[Path::new(source)];
        assert_eq!(change.date_source, Some(expected));
        assert_eq!(change.destination, Path::new("photos/2021-03-15/old.png"));
    }
}

#[test]
fn invalid_working_date_aborts_before_fallback() {
    let error = dated_plan(
        &mut Script::default(),
        vec![Instruction::DateSort(vec![
            DateSource::Path,
            DateSource::Exif,
        ])],
        &["photos/20240231.jpg"],
    )
    .unwrap_err();
    assert!(
        error
            .root_cause()
            .to_string()
            .contains("invalid calendar date")
    );
}

#[cfg(unix)]
#[test]
fn date_sort_never_decodes_an_opaque_basename() {
    use std::os::unix::ffi::OsStrExt;
    let filename = std::ffi::OsStr::from_bytes(b"image-\xff.jpg");
    let path = Path::new("photos/20240229").join(filename);
    let mut file = WorkingFile {
        source: path.clone(),
        name: None,
        digest: None,
        folder: Some((
            DateSource::Exif,
            NaiveDate::from_ymd_opt(2021, 3, 15).unwrap(),
        )),
    };
    let mut interpreter = Interpreter {
        output: &Output::new(Verbosity::Silent),
        effects: &mut Script::default(),
    };
    interpreter
        .date_sort(
            Path::new("photos"),
            &mut file,
            &[DateSource::Path],
            &mut Dates::default(),
        )
        .unwrap();
    let mut plan = Plan::new();
    file.finish(Path::new("photos"), &mut plan).unwrap();
    assert_eq!(
        plan.changes[&path].destination,
        Path::new("photos/2021-03-15").join(filename)
    );
}

#[test]
fn parsed_date_sort_composes_with_reorder_and_generators_on_the_original_source() {
    let mut script = Script {
        hashes: [("20240229 Blue Sky.JPG", Ok("hash".into()))].into(),
        answers: [("Blue Sky", Ok("2 1".into()))].into(),
        numbers: [(1..=9, 7)].into(),
        ..Script::default()
    };
    let plan = evaluate(
        &mut script,
        "tss p,d 0 9,o,s l u,er,p '{X}' '{1}-{rng9}-{sha}'",
        &["20240229 Blue Sky.JPG"],
    )
    .unwrap();
    let change = &plan.changes[Path::new("20240229 Blue Sky.JPG")];
    assert_eq!(
        change.destination,
        Path::new("./2024-02-29/sky_blue-7-hash")
    );
}

#[test]
fn date_sort_does_not_turn_intermediate_text_into_a_path() {
    let mut script = Script::default();
    let plan = evaluate(
        &mut script,
        "i 0 '../20240229/',tss p,d 0 12",
        &["photo.jpg"],
    )
    .unwrap();
    assert_eq!(
        plan.changes[Path::new("photo.jpg")].destination,
        Path::new("./2024-02-29/photo.jpg")
    );
    let error = evaluate(&mut script, "i 0 '../20240229/',tss p", &["photo.jpg"]).unwrap_err();
    assert!(error.to_string().contains("not a plain file name"));
}

#[test]
fn corrected_name_precedes_patterns_but_preserves_physical_source() {
    let original = std::path::PathBuf::from("exception.txt");
    let names = std::collections::HashMap::from([(
        original.clone(),
        super::Name::of(std::path::Path::new("Trip-42.jpg")).unwrap(),
    )]);
    let program = super::super::parse_program("p '{A}-{N}' '{2} {1}',s l u").unwrap();
    let output = crate::ocd::output::Output::new(crate::ocd::options::Verbosity::Silent);
    let mut effects = super::SystemEffects::default();
    let plan = super::Interpreter {
        output: &output,
        effects: &mut effects,
    }
    .evaluate_with_names(
        std::path::Path::new("."),
        &program,
        vec![original.clone()],
        super::Dates::default(),
        &names,
    )
    .unwrap();
    assert_eq!(
        plan.changes.get(&original).unwrap().destination,
        std::path::Path::new("42_trip.jpg")
    );
    assert_eq!(plan.changes.len(), 1);
}
