//! Command-line behavior of `ocd tss`, pinned before refactoring.
//! Tests marked CURRENT BEHAVIOR record output that is questionable but must
//! change only on purpose.
//!
//! Fixtures use dated paths to avoid relying on filesystem creation times.

use crate::common::listing;
use crate::common::ocd;
use crate::common::tree;

const IMAGES: [&str; 3] = [
    "20240229_x.png",
    "3 March 2021.jpeg",
    "IMG 2023-01-05 a.jpg",
];

#[test]
fn invalid_first_date_aborts_before_any_move() {
    let images = ["2024-01-01.jpg", "trip-2023-02-29-to-2024-03-01.jpg"];
    let dir = tree(&images);
    ocd(&dir)
        .args(["tss", "--yes"])
        .assert()
        .failure()
        .stderr(predicates::str::contains(
            "invalid calendar date '2023-02-29'",
        ))
        .stderr(predicates::str::contains(
            "./trip-2023-02-29-to-2024-03-01.jpg",
        ));
    assert_eq!(listing(&dir), images);
}

#[test]
fn relative_and_absolute_roots_find_dates_above_the_selected_directory() {
    let dir = tree(&[
        "2021-02-02/photos/holiday.jpg",
        "2021-02-02/photos/2020-01-01/notes.txt",
        "2021-02-02/photos/IMG_20240315.jpg",
    ]);
    let photos = dir.path().join("2021-02-02/photos");
    for root in [
        std::path::Path::new("."),
        photos.as_path(),
        std::path::Path::new("2020-01-01/.."),
    ] {
        ocd(&dir)
            .current_dir(&photos)
            .args(["tss", "--dry-run", "--dir"])
            .arg(root)
            .assert()
            .success()
            .stdout(predicates::str::contains(format!(
                "moved to {}",
                root.join("2021-02-02").display()
            )))
            .stdout(predicates::str::contains(format!(
                "moved to {}",
                root.join("2024-03-15").display()
            )));
    }
}

#[test]
fn recursive_sort_uses_the_nearest_dated_parent() {
    let dir = tree(&["2020-01-01/2 Feb 2021/album/photo.jpg"]);
    ocd(&dir)
        .args(["tss", "--yes", "--recurse"])
        .assert()
        .success();
    assert!(dir.path().join("2021-02-02/photo.jpg").is_file());
}

/// Directories are named `YYYY-MM-DD`.
#[test]
fn dry_run_prints_the_plan_and_changes_nothing() {
    let dir = tree(&IMAGES);
    ocd(&dir)
        .args(["tss", "--dry-run"])
        .assert()
        .success()
        .stdout(
            "./20240229_x.png       moved to ./2024-02-29\n\
             ./3 March 2021.jpeg    moved to ./2021-03-03\n\
             ./IMG 2023-01-05 a.jpg moved to ./2023-01-05\n",
        )
        .stderr("");
    assert_eq!(listing(&dir), IMAGES);
}

#[test]
fn high_verbosity_prints_the_long_plan_with_the_date_source() {
    let dir = tree(&["20240229_x.png"]);
    let rule = "-".repeat(80);
    let expected = format!(
        "{rule}\nResult:\n  move\n    * date source: Some(Path)\n    - ./20240229_x.png\n    > ./2024-02-29\n"
    );
    ocd(&dir)
        .args(["tss", "--dry-run", "-vv"])
        .assert()
        .success()
        .stdout(expected);
}

#[test]
fn yes_moves_each_image_into_a_directory_named_after_its_date() {
    let dir = tree(&IMAGES);
    ocd(&dir).args(["tss", "--yes"]).assert().success();
    assert_eq!(
        listing(&dir),
        [
            "2021-03-03/",
            "2021-03-03/3 March 2021.jpeg",
            "2023-01-05/",
            "2023-01-05/IMG 2023-01-05 a.jpg",
            "2024-02-29/",
            "2024-02-29/20240229_x.png",
        ]
    );
}

#[test]
fn files_that_are_hidden_or_not_images_are_left_alone() {
    let dir = tree(&[
        ".2024-02-29.jpg",
        "2024-02-29 notes.txt",
        "sub/2024-02-29.jpg",
    ]);
    ocd(&dir)
        .args(["tss", "--yes"])
        .assert()
        .success()
        .stdout("");
    assert_eq!(
        listing(&dir),
        [
            ".2024-02-29.jpg",
            "2024-02-29 notes.txt",
            "sub/",
            "sub/2024-02-29.jpg"
        ]
    );
}

/// CURRENT BEHAVIOR: files found in subdirectories move to date directories
/// directly below the directory `tss` runs in, not next to the file.
#[test]
fn recurse_moves_images_from_subdirectories_to_the_top() {
    let dir = tree(&["sub/2024-02-29.jpg"]);
    ocd(&dir)
        .args(["tss", "--yes", "--recurse"])
        .assert()
        .success();
    assert_eq!(
        listing(&dir),
        ["2024-02-29/", "2024-02-29/2024-02-29.jpg", "sub/"]
    );
}

#[test]
fn silent_prints_nothing() {
    let dir = tree(&["20240229_x.png"]);
    ocd(&dir)
        .args(["tss", "--yes", "--silent"])
        .assert()
        .success()
        .stdout("");
    assert_eq!(listing(&dir), ["2024-02-29/", "2024-02-29/20240229_x.png"]);
}

/// This used to panic.
#[test]
fn source_option_is_reported_as_not_implemented() {
    let dir = tree(&["20240229_x.png"]);
    ocd(&dir)
        .args(["tss", "--yes", "--source"])
        .assert()
        .code(1)
        .stderr("Error: --source is not implemented yet\n");
    assert_eq!(listing(&dir), ["20240229_x.png"]);
}
