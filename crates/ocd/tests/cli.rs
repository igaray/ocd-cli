use std::process::Command;
use tempfile::tempdir;

#[test]
fn missing_required_input_is_rejected() {
    let output = Command::new(env!("CARGO_BIN_EXE_ocd"))
        .args(["pkb", "bmcleaner"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("<INPUT>"));
}

#[test]
fn fatal_bmcleaner_error_returns_nonzero() {
    let directory = tempdir().unwrap();
    let missing = directory.path().join("guaranteed-missing.md");
    let output = Command::new(env!("CARGO_BIN_EXE_ocd"))
        .args(["pkb", "bmcleaner"])
        .arg(missing)
        .current_dir(directory.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).starts_with("Error: "));
}
