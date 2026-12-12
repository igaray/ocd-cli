//! Tests for the bookmark cleaner.

use super::*;
use crate::ocd::pkb::bmcleaner::title::shortcut_title;
use std::io;
use std::path::Path;
use tempfile::tempdir;
use tempfile::tempdir_in;

fn regex() -> Regex {
    Regex::new(LINK_PATTERN).unwrap()
}

#[test]
fn classifies_and_renders_markdown() {
    let untitled = classify_line(&regex(), 4, "  - https://example.test".to_owned());
    assert_eq!(
        untitled,
        Line::UntitledLink {
            index: 4,
            header: "  - ".to_owned(),
            link: "https://example.test".to_owned(),
        }
    );
    assert_eq!(
        render_line(&untitled),
        "  - [Unknown title](https://example.test)"
    );

    let titled = classify_line(&regex(), 5, "- [Example](https://example.test)".to_owned());
    assert_eq!(render_line(&titled), "- [Example](https://example.test)");

    let text = classify_line(&regex(), 6, "ordinary text".to_owned());
    assert_eq!(render_line(&text), "ordinary text");
}

#[test]
fn rejects_lexical_and_canonical_path_aliases() {
    let directory = tempdir().unwrap();
    let input = directory.path().join("input.md");
    File::create(&input).unwrap();
    let lexical_alias = directory.path().join(".").join("input.md");
    let log = directory.path().join("log.txt");
    assert!(validate_distinct_paths(&input, &lexical_alias, &log).is_err());
}

#[test]
fn case_alias_validation_follows_destination_filesystem() {
    let directory = tempdir().unwrap();
    let input = directory.path().join("input.md");
    File::create(&input).unwrap();
    let output = directory.path().join("Result.md");
    let log = directory.path().join("result.md");
    let aliases = test_filesystem_aliases(directory.path(), "Result.md", "result.md");
    assert_eq!(
        validate_distinct_paths(&input, &output, &log).is_err(),
        aliases
    );
}

#[cfg(target_os = "macos")]
#[test]
fn unicode_normalization_alias_validation_follows_destination_filesystem() {
    let directory = tempdir().unwrap();
    let input = directory.path().join("input.md");
    File::create(&input).unwrap();
    let output = directory.path().join("é.md");
    let log = directory.path().join("e\u{301}.md");
    let aliases = test_filesystem_aliases(directory.path(), "é.md", "e\u{301}.md");
    assert_eq!(
        validate_distinct_paths(&input, &output, &log).is_err(),
        aliases
    );
}

#[test]
fn directory_log_destination_leaves_existing_output_unchanged() {
    let directory = tempdir().unwrap();
    let input = directory.path().join("input.md");
    let output = directory.path().join("output.md");
    let log = directory.path().join("log");
    std::fs::write(&input, "- https://x.com/example\n").unwrap();
    std::fs::write(&output, "existing output\n").unwrap();
    std::fs::create_dir(&log).unwrap();

    assert!(
        run(&BookmarkCleanerArgs {
            input,
            output: output.clone(),
            log,
        })
        .is_err()
    );
    assert_eq!(
        std::fs::read_to_string(&output).unwrap(),
        "existing output\n"
    );
}

#[cfg(unix)]
#[test]
fn rejects_symlink_destinations() {
    use std::os::unix::fs::symlink;

    let directory = tempdir().unwrap();
    let input = directory.path().join("input.md");
    let target = directory.path().join("target.md");
    let output = directory.path().join("output.md");
    let log = directory.path().join("log.md");
    std::fs::write(&input, "text\n").unwrap();
    std::fs::write(&target, "target\n").unwrap();
    symlink(&target, &output).unwrap();

    assert!(run(&BookmarkCleanerArgs { input, output, log }).is_err());
    assert_eq!(std::fs::read_to_string(target).unwrap(), "target\n");

    let dangling = directory.path().join("dangling.md");
    symlink(directory.path().join("missing-target.md"), &dangling).unwrap();
    assert!(validate_destination(&dangling).is_err());
}

#[cfg(unix)]
#[test]
fn rejects_cross_directory_input_symlink_alias_without_modifying_target() {
    use std::os::unix::fs::symlink;

    let directory = tempdir().unwrap();
    let input_directory = directory.path().join("input");
    let output_directory = directory.path().join("output");
    std::fs::create_dir(&input_directory).unwrap();
    std::fs::create_dir(&output_directory).unwrap();
    let output = output_directory.join("bookmarks.md");
    let input = input_directory.join("bookmarks.md");
    let log = output_directory.join("bmcleaner.log");
    std::fs::write(&output, "existing bookmarks\n").unwrap();
    symlink(&output, &input).unwrap();

    assert!(
        run(&BookmarkCleanerArgs {
            input,
            output: output.clone(),
            log,
        })
        .is_err()
    );
    assert_eq!(
        std::fs::read_to_string(output).unwrap(),
        "existing bookmarks\n"
    );
}

#[test]
fn overwrites_existing_regular_files() {
    let directory = tempdir().unwrap();
    let input = directory.path().join("input.md");
    let output = directory.path().join("output.md");
    let log = directory.path().join("log.md");
    std::fs::write(&input, "- https://x.com/example\n").unwrap();
    std::fs::write(&output, "old output\n").unwrap();
    std::fs::write(&log, "old log\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        std::fs::set_permissions(&output, std::fs::Permissions::from_mode(0o640)).unwrap();
    }

    run(&BookmarkCleanerArgs {
        input,
        output: output.clone(),
        log: log.clone(),
    })
    .unwrap();

    assert_eq!(
        std::fs::read_to_string(&output).unwrap(),
        "- [X/Twitter](https://x.com/example)\n"
    );
    assert_eq!(std::fs::read_to_string(log).unwrap(), "");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        assert_eq!(
            std::fs::metadata(&output).unwrap().permissions().mode() & 0o777,
            0o640
        );
    }
}

#[test]
fn shortcuts_include_x_without_public_network_access() {
    assert_eq!(shortcut_title("https://x.com/example"), Some("X/Twitter"));
    assert_eq!(
        shortcut_title("https://news.ycombinator.com/item?id=1"),
        Some("HN")
    );
    assert_eq!(
        shortcut_title("https://www.reddit.com/r/rust"),
        Some("Reddit")
    );
    assert_eq!(shortcut_title("https://x.com.example.test/path"), None);
    assert_eq!(
        shortcut_title("https://news.ycombinator.com.example.test/path"),
        None
    );
    assert_eq!(
        shortcut_title("https://www.reddit.com.example.test/path"),
        None
    );
}

#[test]
fn x_shortcut_processes_without_public_network_access() {
    let directory = tempdir().unwrap();
    let input = directory.path().join("input.md");
    let output = directory.path().join("output.md");
    let log = directory.path().join("bmcleaner.log");
    std::fs::write(&input, "- https://x.com/example\n").unwrap();

    run(&BookmarkCleanerArgs {
        input,
        output: output.clone(),
        log: log.clone(),
    })
    .unwrap();

    assert_eq!(
        std::fs::read_to_string(output).unwrap(),
        "- [X/Twitter](https://x.com/example)\n"
    );
    assert_eq!(std::fs::read_to_string(log).unwrap(), "");
}

fn test_filesystem_aliases(parent: &Path, first: &str, second: &str) -> bool {
    let probe = tempdir_in(parent).unwrap();
    File::options()
        .write(true)
        .create_new(true)
        .open(probe.path().join(first))
        .unwrap();
    match File::options()
        .write(true)
        .create_new(true)
        .open(probe.path().join(second))
    {
        Ok(_) => false,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => true,
        Err(error) => panic!("unexpected filesystem probe error: {error}"),
    }
}
