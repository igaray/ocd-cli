//! Ordering determines the sequence fed to the interpreter, not just the display.
use crate::common::{ocd, tree};
use std::time::{Duration, SystemTime};

fn sources(dir: &assert_fs::TempDir, args: &[&str]) -> Vec<String> {
    let result = ocd(dir)
        .args(["mrn", "--noui", "--dry-run"])
        .args(args)
        .arg("p '{X}' '{sng}'")
        .assert()
        .success();
    std::str::from_utf8(&result.get_output().stdout)
        .unwrap()
        .lines()
        .map(|line| {
            line.strip_prefix("rename ./")
                .unwrap()
                .split_once(" to ")
                .unwrap()
                .0
                .trim_end()
                .to_string()
        })
        .collect()
}

#[test]
fn default_groups_extensions_and_modifiers_change_text_comparison() {
    let dir = tree(&["Track10.jpg", "track2.JPG", "b.txt", "README", "A.txt"]);
    assert_eq!(
        sources(&dir, &[]),
        ["README", "track2.JPG", "Track10.jpg", "A.txt", "b.txt"]
    );
    assert_eq!(
        sources(&dir, &["--sort", "name"]),
        ["A.txt", "b.txt", "README", "track2.JPG", "Track10.jpg"]
    );
    assert_eq!(
        sources(&dir, &["--lexical"]),
        ["README", "Track10.jpg", "track2.JPG", "A.txt", "b.txt"]
    );
    assert_eq!(
        sources(&dir, &["--sort", "name", "--case-sensitive"]),
        ["A.txt", "README", "Track10.jpg", "b.txt", "track2.JPG"]
    );
}

#[test]
fn size_and_modified_use_metadata_before_numbering() {
    let dir = tree(&["a", "b"]);
    std::fs::write(dir.path().join("a"), "large").unwrap();
    let file = std::fs::File::options()
        .write(true)
        .open(dir.path().join("b"))
        .unwrap();
    file.set_modified(
        SystemTime::UNIX_EPOCH
            .checked_add(Duration::from_secs(1_000_000_000))
            .unwrap(),
    )
    .unwrap();
    for sort in ["size", "modified"] {
        assert_eq!(sources(&dir, &["--sort", sort]), ["b", "a"]);
        assert_eq!(sources(&dir, &["--sort", sort, "--reverse"]), ["a", "b"]);
    }
}

#[test]
fn recursive_numbering_keeps_unselected_folders_together() {
    let dir = tree(&["z.txt", "dir10/a.txt", "dir2/y.txt", "dir2/z.txt"]);
    ocd(&dir).args(["mrn", "--noui","--recurse","--dry-run","p '{X}' '{sng}'"])
        .assert().success().stdout("rename ./dir2/y.txt  to ./dir2/1.txt\nrename ./dir2/z.txt  to ./dir2/2.txt\nrename ./dir10/a.txt to ./dir10/3.txt\nrename ./z.txt       to ./4.txt\n");
}
