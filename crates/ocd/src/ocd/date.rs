//! Date extraction for files, shared by `tss` and the `{D}` florb of `mrn`.
//!
//! A date can come from the file name, from EXIF data or from the filesystem
//! metadata. [`DateSource`] records which one was used.

use anyhow::Result;
use anyhow::anyhow;
use chrono::Datelike;
use chrono::NaiveDateTime;
use exif::In;
use exif::Tag;
use exif::Value;
use regex::Captures;
use regex::Regex;
use std::path::Path;
use std::path::PathBuf;
use std::sync::LazyLock;

// The default date regex string.
pub const DATE_FLORB_REGEX_STR: &str = r"(?<date>[0-9];{4}.?[0-9]{2}.?[0-9]{2}|(?:(?:\d{1,2})\s(?i)(?:jan|january|feb|february|mar|march|apr|april|may|jun|june|jul|july|aug|august|sep|september|oct|october|nov|november|dec|december)\s(?:\d{1,4})))";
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

#[derive(Debug, PartialEq, Eq)]
pub enum DateSource {
    Filename,
    Exif,
    Filesystem,
}

/// Finds the first date in `haystack`, as year, month and day.
pub fn regex_date(haystack: &str) -> Result<Option<(u32, u32, u32)>> {
    Ok(datefinder_regex()?
        .captures(haystack)
        .and_then(|capture| captured_date(&capture)))
}

/// Reads the date out of a datefinder match: case A is numeric, case B names
/// the month. `None` when a group is missing or its number does not fit.
fn captured_date(capture: &Captures) -> Option<(u32, u32, u32)> {
    let text = |name: &str| capture.name(name).map(|group| group.as_str());
    let number = |name: &str| text(name)?.parse::<u32>().ok();
    if capture.name("a").is_some() {
        Some((number("y1")?, number("m1")?, number("d1")?))
    } else {
        let month = english_month_to_number(text("m2")?)?;
        Some((number("y2")?, month, number("d2")?))
    }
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
pub fn filename_date(file_name: &Path) -> Result<Option<(DateSource, u32, u32, u32)>> {
    let Some(file_name) = file_name.to_str() else {
        return Ok(None);
    };
    let date = regex_date(file_name)?;
    Ok(date.map(|(year, month, day)| (DateSource::Filename, year, month, day)))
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
pub fn exif_date(path: &PathBuf) -> Option<(DateSource, u32, u32, u32)> {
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
    let (year, month, day) =
        if let Ok(parsed) = NaiveDateTime::parse_from_str(&text, "%Y:%m:%d %H:%M:%S") {
            (parsed.year(), parsed.month(), parsed.day())
        } else {
            let parsed = dateparser::parse(&text).ok()?;
            (parsed.year(), parsed.month(), parsed.day())
        };
    // A year before year 0 is not a usable date.
    let year = u32::try_from(year).ok()?;
    Some((DateSource::Exif, year, month, day))
}

/// Attempts to extract the date from the filesystem metadata.
/// In order, this function tries to:
/// - obtain the file metadata
/// - get the `created` field
/// - check whether the created is the same as the current date
pub fn metadata_date(path: &PathBuf) -> Option<(DateSource, u32, u32, u32)> {
    std::fs::metadata(path).ok().and_then(|metadata| {
        metadata.created().ok().and_then(|system_time| {
            let today: chrono::DateTime<chrono::offset::Local> = chrono::Local::now();
            let creation_date: chrono::DateTime<chrono::offset::Local> =
                chrono::DateTime::from(system_time);
            if creation_date == today {
                None
            } else {
                let year = u32::try_from(creation_date.year()).ok()?;
                let month = creation_date.month();
                let day = creation_date.day();
                Some((DateSource::Filesystem, year, month, day))
            }
        })
    })
}

#[cfg(test)]
mod test {
    use super::*;
    use std::path::Path;

    #[test]
    fn filename_date1() {
        let file_name = Path::new("An image file from 2024-12-31.jpg");
        let expected = Some((DateSource::Filename, 2024, 12, 31));
        let result = filename_date(file_name).unwrap();
        assert_eq!(expected, result);
    }

    #[test]
    fn filename_date2() {
        let file_name = Path::new("An image file from 20241231.jpg");
        let expected = Some((DateSource::Filename, 2024, 12, 31));
        let result = filename_date(file_name).unwrap();
        assert_eq!(expected, result);
    }

    #[test]
    fn filename_date3() {
        let file_name = Path::new("An image file from 2024-12-01 to 2024-12-31.jpg");
        let expected = Some((DateSource::Filename, 2024, 12, 1));
        let result = filename_date(file_name).unwrap();
        assert_eq!(expected, result);
    }

    #[test]
    fn built_in_date_pattern_compiles() {
        assert!(datefinder_regex().is_ok());
    }

    #[test]
    fn regex_date_reads_a_named_month() {
        assert_eq!(regex_date("3 March 2021").unwrap(), Some((2021, 3, 3)));
        assert_eq!(regex_date("21 dec 1999").unwrap(), Some((1999, 12, 21)));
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
}
