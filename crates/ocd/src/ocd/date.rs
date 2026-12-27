//! Date extraction for files, shared by `tss` and the `{D}` florb of `mrn`.
//!
//! A date can come from the path, from EXIF data or from the filesystem
//! metadata. [`DateSource`] records which one was used.

use anyhow::Context;
use anyhow::Result;
use anyhow::anyhow;
use chrono::NaiveDate;
use chrono::NaiveDateTime;
use exif::In;
use exif::Tag;
use exif::Value;
use regex::Captures;
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

use crate::ocd::output::Output;

pub const IMAGE_EXTENSIONS: [&str; 6] = ["jpg", "jpeg", "tif", "tiff", "webp", "png"];

/// Stop at the first usable date or error. Missing metadata is not an error.
pub fn find_date(
    path: &Path,
    sources: &[DateSource],
    output: &Output,
) -> Result<Option<(DateSource, NaiveDate)>> {
    for source in sources {
        let date = match source {
            DateSource::Path => working_path_date(path, None, None)?,
            DateSource::Exif => exif_date(path),
            DateSource::Filesystem => metadata_date(path),
        };
        output.date_lookup(path, *source, date.map(|(_, day)| day));
        if date.is_some() {
            return Ok(date);
        }
    }
    Ok(None)
}

#[derive(Clone, Copy)]
enum CaptureMode {
    Match,
    Extract,
}

/// MRN supplies its own capture around each florb. Only the standalone
/// date finder needs named groups for the calendar components.
fn date_pattern(mode: CaptureMode) -> String {
    let group = |name: &str, pattern: &str| match mode {
        CaptureMode::Match => format!("(?:{pattern})"),
        CaptureMode::Extract => format!("(?<{name}>{pattern})"),
    };

    let year = group("y1", r"1[0-9]{3}|20[0-9]{2}");
    let month = group("m1", r"[0-9]{2}");
    let day = group("d1", r"[0-9]{2}");
    // Never consume a digit from an adjacent field as a separator.
    let numeric = format!(r"{year}\D?{month}\D?{day}");

    let day = group("d2", r"[0-9]{1,2}");
    let month = group(
        "m2",
        r"(?i:jan|january|feb|february|mar|march|apr|april|may|jun|june|jul|july|aug|august|sep|september|oct|october|nov|november|dec|december)",
    );
    let year = group("y2", r"[0-9]{1,4}");
    format!(r"(?:{numeric}|{day}\s{month}\s{year})")
}

/// The date candidate pattern without internal captures, for MRN's `{D}`.
pub fn date_florb_pattern() -> &'static str {
    static PATTERN: LazyLock<String> = LazyLock::new(|| date_pattern(CaptureMode::Match));
    &PATTERN
}

static DEFAULT_DATEFINDER_REGEX: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| Regex::new(&date_pattern(CaptureMode::Extract)));

/// The compiled default datefinder regex.
fn datefinder_regex() -> Result<&'static Regex> {
    DEFAULT_DATEFINDER_REGEX
        .as_ref()
        .map_err(|error| anyhow!("invalid built-in date pattern: {error}"))
}

/// Where a date was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum DateSource {
    Path,
    Exif,
    Filesystem,
}

/// Returns the first date, or an error if the first candidate is invalid.
pub fn regex_date(haystack: &str) -> Result<Option<NaiveDate>> {
    let Some(capture) = datefinder_regex()?.captures(haystack) else {
        return Ok(None);
    };
    let candidate = capture
        .get(0)
        .ok_or_else(|| anyhow!("missing date capture"))?;
    let date = captured_date(&capture).ok_or_else(|| {
        anyhow!(
            "invalid calendar date '{}' in '{haystack}'",
            candidate.as_str()
        )
    })?;
    Ok(Some(date))
}

/// Reads a numeric date or one with a named month.
fn captured_date(capture: &Captures) -> Option<NaiveDate> {
    let text = |name: &str| capture.name(name).map(|group| group.as_str());
    let number = |name: &str| text(name)?.parse::<u32>().ok();
    let (year, month, day) = if capture.name("y1").is_some() {
        (number("y1")?, number("m1")?, number("d1")?)
    } else {
        let month = english_month_to_number(text("m2")?)?;
        (number("y2")?, month, number("d2")?)
    };
    NaiveDate::from_ymd_opt(year.try_into().ok()?, month, day)
}

fn english_month_to_number(month: &str) -> Option<u32> {
    let number = match month.to_lowercase().as_str() {
        "jan" | "january" => 1,
        "feb" | "february" => 2,
        "mar" | "march" => 3,
        "apr" | "april" => 4,
        "may" => 5,
        "jun" | "june" => 6,
        "jul" | "july" => 7,
        "aug" | "august" => 8,
        "sep" | "september" => 9,
        "oct" | "october" => 10,
        "nov" | "november" => 11,
        "dec" | "december" => 12,
        _ => return None,
    };
    Some(number)
}

/// Searches the absolute path from the filename outwards, one component
/// at a time. A non-UTF-8 path supplies no date.
#[cfg(test)]
pub fn path_date(path: &Path) -> Result<Option<(DateSource, NaiveDate)>> {
    working_path_date(path, None, None)
}

/// A rewritten basename is one text field, never a filesystem path. Once a
/// date folder has been assigned it is the nearest dated parent, even though
/// that directory need not exist yet.
pub fn working_path_date(
    path: &Path,
    name: Option<&str>,
    folder: Option<NaiveDate>,
) -> Result<Option<(DateSource, NaiveDate)>> {
    // absolute() preserves .. on Unix. Don't infer a date from a directory
    // we backed out of, or resolve the image itself if it is a symlink.
    let absolute = match (path.parent(), path.file_name()) {
        (Some(parent), Some(name))
            if parent
                .components()
                .any(|c| c == std::path::Component::ParentDir) =>
        {
            parent.canonicalize().map(|dir| dir.join(name))
        }
        _ => std::path::absolute(path),
    }
    .with_context(|| format!("failed to make {} absolute", path.display()))?;
    let Some(text) = absolute.to_str() else {
        return Ok(None);
    };
    let mut components = text.rsplit(std::path::MAIN_SEPARATOR);
    let original = components.next().unwrap_or_default();
    let filename = name.unwrap_or(original);
    let date = regex_date(filename)
        .with_context(|| format!("failed to infer date from {}", path.display()))?;
    if let Some(day) = date.or(folder) {
        return Ok(Some((DateSource::Path, day)));
    }
    for component in components {
        if let Some(date) = regex_date(component)
            .with_context(|| format!("failed to infer date from {}", path.display()))?
        {
            return Ok(Some((DateSource::Path, date)));
        }
    }
    Ok(None)
}

/// Reads the primary EXIF `DateTimeOriginal` tag. Missing or unreadable
/// metadata leaves the next date source available.
pub fn exif_date(path: &Path) -> Option<(DateSource, NaiveDate)> {
    let file = std::fs::File::open(path).ok()?;
    let mut bufreader = std::io::BufReader::new(&file);
    let exif = exif::Reader::new()
        .read_from_container(&mut bufreader)
        .ok()?;
    let field = exif.get_field(Tag::DateTimeOriginal, In::PRIMARY)?;
    Some((DateSource::Exif, parse_exif_date(&field.value)?))
}

/// Prefer the EXIF timestamp format, but accept nonstandard camera dates.
fn parse_exif_date(value: &Value) -> Option<NaiveDate> {
    let Value::Ascii(values) = value else {
        return None;
    };
    let text = std::str::from_utf8(values.first()?)
        .ok()?
        .trim_end_matches('\0');
    if text.is_empty() || text.contains('\0') {
        return None;
    }
    if let Ok(timestamp) = NaiveDateTime::parse_from_str(text, "%Y:%m:%d %H:%M:%S") {
        return Some(timestamp.date());
    }
    Some(dateparser::parse(text).ok()?.date_naive())
}

/// The date a file was created, from the filesystem metadata, in the machine's
/// local time. `None` when the file was created today: such a file was most
/// likely just copied, so its original creation date is lost.
pub fn metadata_date(path: &Path) -> Option<(DateSource, NaiveDate)> {
    let created = std::fs::metadata(path).ok()?.created().ok()?;
    let created = chrono::DateTime::<chrono::Local>::from(created).naive_local();
    let now = chrono::Local::now().naive_local();
    Some((DateSource::Filesystem, earlier_day(created, now)?))
}

/// The date of `created`, unless it falls on the same calendar day as `now`.
/// Both are local times.
fn earlier_day(created: NaiveDateTime, now: NaiveDateTime) -> Option<NaiveDate> {
    if created.date() == now.date() {
        None
    } else {
        Some(created.date())
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use std::path::Path;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    #[test]
    fn dates_display_zero_padded() {
        assert_eq!(date(2024, 2, 9).to_string(), "2024-02-09");
        assert_eq!(date(1999, 12, 31).to_string(), "1999-12-31");
        assert_eq!(date(987, 1, 1).to_string(), "0987-01-01");
    }

    #[test]
    fn path_dates_start_at_the_filename_and_work_outwards() {
        for (path, expected) in [
            (
                "/2023-02-29/An image file from 2024-12-31.jpg",
                date(2024, 12, 31),
            ),
            (
                "/2020-01-01/2021-02-02/IMG_20241231.jpg",
                date(2024, 12, 31),
            ),
            ("/2020-01-01/2021-02-02/photo.jpg", date(2021, 2, 2)),
            ("/31 March 2023/album/photo.jpg", date(2023, 3, 31)),
            ("/2024-12-01 to 2024-12-31.jpg", date(2024, 12, 1)),
        ] {
            assert_eq!(
                path_date(Path::new(path)).unwrap(),
                Some((DateSource::Path, expected)),
                "{path}"
            );
        }
    }

    #[test]
    fn working_text_replaces_original_name_without_resolving_paths() {
        let source = Path::new("/2020-01-01/20210203.jpg");
        let lookup = |name, folder| {
            working_path_date(source, Some(name), folder)
                .unwrap()
                .unwrap()
                .1
        };
        assert_eq!(lookup("../new.jpg", None), date(2020, 1, 1));
        assert_eq!(lookup("new.jpg", Some(date(2023, 2, 2))), date(2023, 2, 2));
        assert_eq!(
            lookup("20240229.jpg", Some(date(2023, 2, 2))),
            date(2024, 2, 29)
        );
    }

    #[test]
    fn dates_cannot_span_directories() {
        assert_eq!(
            path_date(Path::new("/photos/2024/03/15/image.jpg")).unwrap(),
            None
        );
    }

    #[test]
    fn invalid_parent_date_stops_the_search() {
        let path = Path::new("/2020-01-01/2023-02-29/photo.jpg");
        let error = path_date(path).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("/2020-01-01/2023-02-29/photo.jpg")
        );
        assert!(
            error
                .root_cause()
                .to_string()
                .contains("invalid calendar date '2023-02-29'")
        );
    }

    #[test]
    fn built_in_date_pattern_compiles() {
        assert!(datefinder_regex().is_ok());
        assert_eq!(Regex::new(date_florb_pattern()).unwrap().captures_len(), 1);
    }

    #[test]
    fn validates_the_first_calendar_date() {
        for text in ["2024-02-29", "29 February 2024"] {
            assert_eq!(regex_date(text).unwrap(), Some(date(2024, 2, 29)));
        }
        for text in [
            "2023-02-29",
            "31 April 2024",
            "20240231",
            "2024-13-01",
            "2024-00-15",
            "2024-01-32",
            "12345678",
        ] {
            let input = format!("from {text} to 2024-03-01");
            let error = regex_date(&input).unwrap_err();
            assert_eq!(
                error.to_string(),
                format!("invalid calendar date '{text}' in '{input}'")
            );
        }
    }

    #[test]
    fn regex_date_reads_a_named_month() {
        assert_eq!(regex_date("3 March 2021").unwrap(), Some(date(2021, 3, 3)));
        assert_eq!(regex_date("21 dec 1999").unwrap(), Some(date(1999, 12, 21)));
    }

    #[test]
    fn regex_date_finds_nothing_in_text_without_a_date() {
        assert_eq!(regex_date("holiday photos").unwrap(), None);
    }

    #[test]
    fn unknown_month_names_are_not_a_month() {
        assert_eq!(english_month_to_number("Smarch"), None);
        assert_eq!(english_month_to_number("SEPTEMBER"), Some(9));
    }

    #[test]
    fn exif_accepts_standard_terminated_and_nonstandard_timestamps() {
        for text in [
            "2024:02:29 13:45:00",
            "2024:02:29 13:45:00\0",
            "2024-02-29T13:45:00Z",
        ] {
            let value = Value::Ascii(vec![text.as_bytes().to_vec()]);
            assert_eq!(parse_exif_date(&value), Some(date(2024, 2, 29)), "{text:?}");
        }
    }

    #[test]
    fn malformed_exif_supplies_no_date() {
        for value in [
            Value::Short(vec![42]),
            Value::Ascii(vec![]),
            Value::Ascii(vec![vec![]]),
            Value::Ascii(vec![vec![0xff]]),
            Value::Ascii(vec![b"\0".to_vec()]),
            Value::Ascii(vec![b"2024:02:29 13:45:00\0junk".to_vec()]),
            Value::Ascii(vec![b"2023:02:29 13:45:00".to_vec()]),
            Value::Ascii(vec![b"2024-02-31".to_vec()]),
            Value::Ascii(vec![b"not a date".to_vec()]),
        ] {
            assert_eq!(parse_exif_date(&value), None, "{value:?}");
        }
    }

    fn local(text: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S").unwrap()
    }

    #[test]
    fn a_file_created_on_an_earlier_day_has_its_creation_date() {
        let now = local("2024-03-10 12:00:00");
        assert_eq!(
            earlier_day(local("2024-03-09 12:00:00"), now),
            Some(date(2024, 3, 9))
        );
        assert_eq!(
            earlier_day(local("2019-12-31 23:59:59"), now),
            Some(date(2019, 12, 31))
        );
    }

    #[test]
    fn a_file_created_today_has_no_date() {
        let now = local("2024-03-10 12:00:00");
        for created in [
            "2024-03-10 00:00:00",
            "2024-03-10 11:59:59",
            "2024-03-10 12:00:00",
            "2024-03-10 23:59:59",
        ] {
            assert_eq!(earlier_day(local(created), now), None, "{created}");
        }
    }

    #[test]
    fn the_day_changes_at_local_midnight() {
        let just_before = local("2024-03-09 23:59:59");
        let just_after = local("2024-03-10 00:00:00");
        assert_eq!(earlier_day(just_before, just_after), Some(date(2024, 3, 9)));
        assert_eq!(earlier_day(just_after, just_after), None);
    }
}
