//! Command-line behavior of `ocd tss`.
//!
//! Only the filesystem-only test relies on the local creation day.

use crate::common::listing;
use crate::common::ocd;
use crate::common::tree;
use predicates::prelude::PredicateBooleanExt;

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
fn undated_images_without_exif_stay_put_without_an_undo_script() {
    let dir = tree(&["holiday.jpg"]);
    ocd(&dir)
        .args(["tss", "--yes", "--undo", "--source", "exif"])
        .assert()
        .success()
        .stdout("");
    assert_eq!(listing(&dir), ["holiday.jpg"]);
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
                "to {}",
                root.join("2021-02-02").display()
            )))
            .stdout(predicates::str::contains(format!(
                "to {}",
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
            "move ./3 March 2021.jpeg    to ./2021-03-03\n\
             move ./IMG 2023-01-05 a.jpg to ./2023-01-05\n\
             move ./20240229_x.png       to ./2024-02-29\n",
        )
        .stderr("");
    assert_eq!(listing(&dir), IMAGES);
}

#[test]
fn high_verbosity_prints_the_long_plan_with_the_date_source() {
    let dir = tree(&["20240229_x.png"]);
    let rule = "-".repeat(80);
    let expected = format!(
        "{rule}\nPlan:\n  move\n    * date source: Path\n    - ./20240229_x.png\n    > ./2024-02-29\n\n1 action planned.\n"
    );
    ocd(&dir)
        .args(["tss", "--dry-run", "-vv"])
        .assert()
        .success()
        .stdout(expected);
}

#[test]
fn debug_traces_only_attempted_sources() {
    let dir = tree(&["20240229.jpg"]);
    ocd(&dir)
        .args([
            "tss",
            "--dry-run",
            "-vvv",
            "--source",
            "exif,path,filesystem",
        ])
        .assert()
        .success()
        .stderr(
            "Date sources: [Exif, Path, Filesystem]\n\
                 ./20240229.jpg: Exif: no usable date\n\
                 ./20240229.jpg: selected Path: 2024-02-29\n",
        );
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
fn only_exact_image_extensions_move_and_keep_their_case() {
    let dir = tree(&[
        "20240229.JPG",
        "20240229.WebP",
        "20240229.notjpg",
        "20240229.fakepng",
    ]);
    ocd(&dir).args(["tss", "--yes"]).assert().success();
    assert_eq!(
        listing(&dir),
        [
            "2024-02-29/",
            "2024-02-29/20240229.JPG",
            "2024-02-29/20240229.WebP",
            "20240229.fakepng",
            "20240229.notjpg",
        ]
    );
}

#[test]
fn custom_extensions_replace_defaults_before_date_lookup() {
    let dir = tree(&[
        "20240229.HEIC",
        "20240229.avif",
        "20240229.Mov",
        "20240229.notheic",
        "20241301.jpg",
    ]);
    ocd(&dir)
        .args([
            "tss",
            "--yes",
            "--extensions",
            ".heic,AVIF",
            "--extensions",
            "mov",
        ])
        .assert()
        .success();
    assert_eq!(
        listing(&dir),
        [
            "2024-02-29/",
            "2024-02-29/20240229.HEIC",
            "2024-02-29/20240229.Mov",
            "2024-02-29/20240229.avif",
            "20240229.notheic",
            "20241301.jpg",
        ]
    );
}

#[test]
fn malformed_extension_lists_are_rejected_before_planning() {
    let dir = tree(&["20240229.jpg"]);
    for value in [".", "jpg,,png", "tar.gz", "dir/jpg"] {
        ocd(&dir)
            .args(["tss", "--yes", "--extensions", value])
            .assert()
            .code(2)
            .stderr(predicates::str::contains("--extensions"));
    }
    assert_eq!(listing(&dir), ["20240229.jpg"]);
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

#[test]
fn hidden_root_is_honored_but_hidden_descendants_are_skipped() {
    for recurse in [false, true] {
        let dir = tree(&[
            ".photos/20240229.jpg",
            ".photos/.20241301.jpg",
            ".photos/.cache/20241301.jpg",
            ".photos/album/.thumbs/20241301.jpg",
            ".photos/album/.20241301.jpg",
            ".photos/album/20240315.jpg",
        ]);
        let mut command = ocd(&dir);
        command.args(["tss", "--dir", ".photos", "--yes"]);
        if recurse {
            command.arg("--recurse");
        }
        // Hidden entries contain impossible dates: even looking them up would fail.
        command.assert().success();
        let root = dir.path().join(".photos");
        assert!(root.join("2024-02-29/20240229.jpg").is_file());
        assert_eq!(root.join("2024-03-15/20240315.jpg").is_file(), recurse);
        assert_eq!(root.join("album/20240315.jpg").is_file(), !recurse);
        for hidden in [
            ".20241301.jpg",
            ".cache/20241301.jpg",
            "album/.thumbs/20241301.jpg",
            "album/.20241301.jpg",
        ] {
            assert!(root.join(hidden).is_file(), "{hidden}");
        }
    }
}

#[test]
fn recursive_sort_skips_sorted_images_and_is_a_no_op_on_rerun() {
    let dir = tree(&["2024-02-29/keep.jpg", "20240229.png", "29 Feb 2024.jpg"]);
    ocd(&dir)
        .args(["tss", "--recurse", "--yes"])
        .assert()
        .success()
        .stdout(predicates::str::contains("keep.jpg").not());
    let sorted = [
        "2024-02-29/",
        "2024-02-29/20240229.png",
        "2024-02-29/29 Feb 2024.jpg",
        "2024-02-29/keep.jpg",
    ];
    assert_eq!(listing(&dir), sorted);
    for mode in ["--dry-run", "--yes"] {
        ocd(&dir)
            .args(["tss", "--recurse", "--undo", mode])
            .assert()
            .success()
            .stdout("");
        assert_eq!(listing(&dir), sorted);
    }
}

/// Files found in subdirectories move to date directories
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

#[test]
fn source_requires_known_values() {
    let dir = tree(&["20240229_x.png"]);
    for args in [
        vec!["--source"],
        vec!["--source", "path,unknown"],
        vec!["--source", "filename"],
    ] {
        ocd(&dir)
            .args(["tss", "--yes"])
            .args(args)
            .assert()
            .code(2)
            .stderr(predicates::str::contains("--source"));
    }
    assert_eq!(listing(&dir), ["20240229_x.png"]);
}

fn tiff_with_timestamp(timestamp: &[u8; 20]) -> Vec<u8> {
    // Little-endian TIFF: primary IFD at 8 points to the EXIF IFD at 26.
    // Its DateTimeOriginal tag points to the 20-byte ASCII value at 44.
    let tiff = b"II\x2a\0\x08\0\0\0\
        \x01\0\x69\x87\x04\0\x01\0\0\0\x1a\0\0\0\0\0\0\0\
        \x01\0\x03\x90\x02\0\x14\0\0\0\x2c\0\0\0\0\0\0\0";
    [tiff.as_slice(), timestamp.as_slice()].concat()
}

#[test]
fn invalid_exif_date_falls_back_to_path_but_only_if_selected() {
    let image = "20240229.tif";
    let dir = tree(&[image]);
    let tiff = tiff_with_timestamp(b"2023:02:29 12:00:00\0");
    std::fs::write(dir.path().join(image), &tiff).unwrap();
    ocd(&dir)
        .args(["tss", "--yes", "--source", "exif", "--undo"])
        .assert()
        .success()
        .stdout("");
    assert_eq!(listing(&dir), [image]);
    ocd(&dir)
        .args(["tss", "--yes", "--source", "exif,path"])
        .assert()
        .success();
    assert_eq!(
        std::fs::read(dir.path().join("2024-02-29/20240229.tif")).unwrap(),
        tiff
    );
}

#[test]
fn source_order_overrides_the_default_and_stops_at_the_first_date() {
    let image = "20240229.tif";
    let dir = tree(&[image]);
    let tiff = tiff_with_timestamp(b"2021:03:15 12:00:00\0");
    std::fs::write(dir.path().join(image), tiff).unwrap();

    for (args, expected) in [
        (vec![], "2024-02-29"),
        (vec!["--source", "exif,path"], "2021-03-15"),
        (
            vec!["--source", "exif", "--source", "path,exif"],
            "2021-03-15",
        ),
        (vec!["--source", "path", "--source", "exif"], "2024-02-29"),
    ] {
        ocd(&dir)
            .args(["tss", "--dry-run"])
            .args(args)
            .assert()
            .success()
            .stdout(predicates::str::contains(format!("to ./{expected}")));
    }

    // A later source must not even be consulted after EXIF succeeds.
    std::fs::rename(dir.path().join(image), dir.path().join("20241301.tif")).unwrap();
    ocd(&dir)
        .args(["tss", "--yes", "--source", "exif,path"])
        .assert()
        .success();
    assert!(dir.path().join("2021-03-15/20241301.tif").is_file());
}

#[test]
fn missing_exif_falls_back_only_to_selected_sources() {
    let dir = tree(&["20240229_x.png"]);
    ocd(&dir)
        .args(["tss", "--yes", "--source", "exif"])
        .assert()
        .success()
        .stdout("");
    assert_eq!(listing(&dir), ["20240229_x.png"]);
    ocd(&dir)
        .args(["tss", "--yes", "--source", "exif,path"])
        .assert()
        .success();
    assert!(dir.path().join("2024-02-29/20240229_x.png").is_file());
}

#[test]
fn filesystem_only_ignores_path_errors_and_files_created_today() {
    let today = chrono::Local::now().date_naive();
    let dir = tree(&["2024-13-01.jpg"]);
    let result = ocd(&dir)
        .args(["tss", "--dry-run", "--source", "filesystem"])
        .assert()
        .success();
    // Crossing local midnight makes yesterday's creation date eligible.
    if chrono::Local::now().date_naive() == today {
        result.stdout("");
    }
}

#[test]
fn created_order_uses_the_same_sources_as_the_destination() {
    let dir = tree(&["a-20240101.tiff", "b-20230101.tiff"]);
    for (name, date) in [
        ("a-20240101.tiff", b"2021:01:01 00:00:00\0"),
        ("b-20230101.tiff", b"2022:01:01 00:00:00\0"),
    ] {
        std::fs::write(dir.path().join(name), tiff_with_timestamp(date)).unwrap();
    }
    ocd(&dir)
        .args([
            "tss",
            "--sort",
            "created",
            "--dry-run",
            "--source",
            "exif,path",
        ])
        .assert()
        .success()
        .stdout("move ./a-20240101.tiff to ./2021-01-01\nmove ./b-20230101.tiff to ./2022-01-01\n");
    ocd(&dir)
        .args(["tss", "--sort", "created", "--dry-run"])
        .assert()
        .success()
        .stdout("move ./b-20230101.tiff to ./2023-01-01\nmove ./a-20240101.tiff to ./2024-01-01\n");
    ocd(&dir)
        .args([
            "mrn",
            "--noui",
            "--sort",
            "created",
            "--dry-run",
            "p '{X}' '{sng}'",
        ])
        .assert()
        .success()
        .stdout("rename ./b-20230101.tiff to ./1.tiff\nrename ./a-20240101.tiff to ./2.tiff\n");
}

// APFS rejects the fixture itself. Exercise the real filesystem on Linux.
#[cfg(target_os = "linux")]
#[test]
fn date_only_execution_preserves_non_utf8_basenames() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let dir = tree(&[]);
    let name = OsStr::from_bytes(b"photo-\xff.tiff");
    let source = dir.path().join(name);
    let tiff = tiff_with_timestamp(b"2021:03:15 12:00:00\0");
    std::fs::write(&source, &tiff).unwrap();
    ocd(&dir)
        .args(["tss", "--yes", "--sort", "created", "--source", "path,exif"])
        .assert()
        .success();
    assert!(!source.exists());
    assert_eq!(
        std::fs::read(dir.path().join("2021-03-15").join(name)).unwrap(),
        tiff
    );
}

#[test]
fn creation_order_reports_each_lookup_once_without_mrn_traces() {
    let dir = tree(&["20240229.jpg"]);
    let result = ocd(&dir)
        .args([
            "tss",
            "--dry-run",
            "-vvv",
            "--sort",
            "created",
            "--source",
            "exif,path",
        ])
        .assert()
        .success();
    let trace = std::str::from_utf8(&result.get_output().stderr).unwrap();
    assert_eq!(trace.matches("Exif: no usable date").count(), 1);
    assert_eq!(trace.matches("selected Path: 2024-02-29").count(), 1);
    assert!(!trace.contains("Applying"));
}

#[test]
fn date_sort_uses_the_specified_priority_even_after_creation_ordering() {
    let dir = tree(&[]);
    let image = "20240229.tiff";
    std::fs::write(
        dir.path().join(image),
        tiff_with_timestamp(b"2021:03:15 12:00:00\0"),
    )
    .unwrap();
    for (rules, expected) in [
        ("tss", "2024-02-29"),
        ("tss e p", "2021-03-15"),
        ("tss p e", "2024-02-29"),
    ] {
        ocd(&dir)
            .args(["mrn", "--noui", "--dry-run", "--sort", "created", rules])
            .assert()
            .success()
            .stdout(format!("move ./{image} to ./{expected}\n"));
    }
    ocd(&dir)
        .args([
            "mrn",
            "--noui",
            "--sort",
            "created",
            "--yes",
            "r '20240229' 'vacation',em 'tif',tss p e",
        ])
        .assert()
        .success();
    assert!(dir.path().join("2021-03-15/vacation.tif").exists());
}
