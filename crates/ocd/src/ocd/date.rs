//! Date extraction for files, shared by `tss` and the `{D}` florb of `mrn`.
//!
//! A date can come from the file name, from EXIF data or from the filesystem
//! metadata. [`DateSource`] records which one was used.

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

/// What the `{D}` florb of `mrn` matches: `YYYY?MM?DD`, where `?` is any one
/// character or none, or `DD MONTH YYYY` with the month name in any case.
/// These are the forms that the date finder below reads.
///
/// It has no capture group, and the case-insensitive part ends with the month
/// name, so it can be put anywhere in a larger expression.
pub const DATE_FLORB_REGEX_STR: &str = r"(?:1\d\d\d|20\d\d).?(?:0[1-9]|1[012]).?(?:0[1-9]|[12]\d|30|31)|\d{1,2}\s(?i:jan|january|feb|february|mar|march|apr|april|may|jun|june|jul|july|aug|august|sep|september|oct|october|nov|november|dec|december)\s\d{1,4}";
/// The default datefinder reges string is the same as the default date regex but includes non-alphanumeric catch-all patterns before and after.
/// Case A: a date in the format YYYY?MM?DD or YYYYMMDD
/// `(?<a>(?<y1>1\d\d\d|20\d\d).?(?<m1>0[1-9]|1[012]).?(?<d1>0[1-9]|[12]\d|30|31))`
/// Case B: case insensitive, DD MONTH YYYY
/// where MONTH may be the full month name or the three letter short version.
/// `(?i)(?<b>(?<d2>\d{1,2})\s(?<m2>jan|january|feb|february|mar|march|apr|april|may|jun|june|jul|july|aug|august|sep|september|oct|october|nov|november|dec|december)\s(?<y2>\d{1,4}))`
const DEFAULT_DATEFINDER_REGEX_STR: &str = r"\D*(?<a>(?<y1>1\d\d\d|20\d\d).?(?<m1>0[1-9]|1[012]).?(?<d1>0[1-9]|[12]\d|30|31))|(?i)(?<b>(?<d2>\d{1,2})\s(?<m2>jan|january|feb|february|mar|march|apr|april|may|jun|june|jul|july|aug|august|sep|september|oct|october|nov|november|dec|december)\s(?<y2>\d{1,4}))\D*";
static DEFAULT_DATEFINDER_REGEX: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| Regex::new(DEFAULT_DATEFINDER_REGEX_STR));

/// The compiled default datefinder regex.
pub fn datefinder_regex() -> Result<&'static Regex> {
    DEFAULT_DATEFINDER_REGEX
        .as_ref()
        .map_err(|error| anyhow!("invalid built-in date pattern: {error}"))
}

/// Where a date was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateSource {
    Filename,
    Exif,
    Filesystem,
}

/// Returns the first date, or an error if the first candidate is invalid.
pub fn regex_date(haystack: &str) -> Result<Option<NaiveDate>> {
    let Some(capture) = datefinder_regex()?.captures(haystack) else {
        return Ok(None);
    };
    let candidate = capture
        .name("a")
        .or_else(|| capture.name("b"))
        .ok_or_else(|| anyhow!("missing date capture"))?;
    let date = captured_date(&capture).ok_or_else(|| {
        anyhow!(
            "invalid calendar date '{}' in '{haystack}'",
            candidate.as_str()
        )
    })?;
    Ok(Some(date))
}

/// Reads a numeric date (a) or one with a named month (b).
fn captured_date(capture: &Captures) -> Option<NaiveDate> {
    let text = |name: &str| capture.name(name).map(|group| group.as_str());
    let number = |name: &str| text(name)?.parse::<u32>().ok();
    let (year, month, day) = if capture.name("a").is_some() {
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

/// Given a filename, extracts a date by matching against a regex.
/// A file name that is not valid UTF-8 has no date.
pub fn filename_date(file_name: &Path) -> Result<Option<(DateSource, NaiveDate)>> {
    let Some(file_name) = file_name.to_str() else {
        return Ok(None);
    };
    let date = regex_date(file_name)?;
    Ok(date.map(|date| (DateSource::Filename, date)))
}

/// Attempts to extract the creation data from the EXIF data in an image file.
/// In order, this function tries to:
/// - open the file
/// - read the exif data
/// - get the `DateTimeOriginal` field
/// - parse the result with `NaiveDateTime::parse_from_str` as a date with format `%Y:%m:%d %H:%M:%S`.
///   This format is specified in the [CIPA EXIF standard document](https://www.cipa.jp/std/documents/download_e.html?DC-008-Translation-2023-E) for the `DateTimeOriginal` tag.
/// - if for some reason the exif tag is not in the right format and
///   `chrono::NaiveDateTime::parse_from_str` cannot parse it, parse the result
///   with `dateparser::parse` as a date with format `"%Y-%m-%d`.
pub fn exif_date(path: &Path) -> Option<(DateSource, NaiveDate)> {
    let file = std::fs::File::open(path).ok()?;
    let mut bufreader = std::io::BufReader::new(&file);
    let exif = exif::Reader::new()
        .read_from_container(&mut bufreader)
        .ok()?;
    let datetimeoriginal = exif.get_field(Tag::DateTimeOriginal, In::PRIMARY)?;
    let Value::Ascii(text) = &datetimeoriginal.value else {
        return None;
    };
    let text = String::from_utf8(text.first()?.clone()).ok()?;
    let date = if let Ok(parsed) = NaiveDateTime::parse_from_str(&text, "%Y:%m:%d %H:%M:%S") {
        parsed.date()
    } else {
        dateparser::parse(&text).ok()?.date_naive()
    };
    Some((DateSource::Exif, date))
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
    fn filename_date1() {
        let file_name = Path::new("An image file from 2024-12-31.jpg");
        let expected = Some((DateSource::Filename, date(2024, 12, 31)));
        let result = filename_date(file_name).unwrap();
        assert_eq!(expected, result);
    }

    #[test]
    fn filename_date2() {
        let file_name = Path::new("An image file from 20241231.jpg");
        let expected = Some((DateSource::Filename, date(2024, 12, 31)));
        let result = filename_date(file_name).unwrap();
        assert_eq!(expected, result);
    }

    #[test]
    fn filename_date3() {
        let file_name = Path::new("An image file from 2024-12-01 to 2024-12-31.jpg");
        let expected = Some((DateSource::Filename, date(2024, 12, 1)));
        let result = filename_date(file_name).unwrap();
        assert_eq!(expected, result);
    }

    #[test]
    fn built_in_date_pattern_compiles() {
        assert!(datefinder_regex().is_ok());
    }

    #[test]
    fn validates_the_first_calendar_date() {
        for text in ["2024-02-29", "29 February 2024"] {
            assert_eq!(regex_date(text).unwrap(), Some(date(2024, 2, 29)));
        }
        for text in ["2023-02-29", "31 April 2024", "20240231"] {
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
