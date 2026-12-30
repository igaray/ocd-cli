//! Checks a [`Plan`] before anything is shown or changed, and refuses one that
//! would overwrite or lose a file. `fs::rename` replaces an existing
//! destination silently, so every destination must be free and distinct.
//!
//! Paths are compared exactly as written. Two different destinations that a
//! case-insensitive filesystem treats as one name are not detected.

use crate::ocd::plan::Plan;
use anyhow::Result;
use anyhow::bail;
use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::Path;
type Destinations<'a> = BTreeMap<&'a Path, &'a Path>;

/// The most problems listed in one error.
const REPORT_LIMIT: usize = 10;

/// Fails when executing `plan` could overwrite or lose a file.
pub fn check(plan: &Plan) -> Result<()> {
    inspect(plan, |_, _| {})
}

/// Associate every problem with the affected paths before limiting the text
/// report. Consumers need not parse filenames out of human-readable errors.
pub fn inspect(plan: &Plan, mut report: impl FnMut(&Path, &str)) -> Result<()> {
    let moves = plan.final_destinations().collect();
    let mut problems = conflicts(&moves, &mut report);
    let directories = required_by(&moves);
    let blocked = blocked_directories(&directories, &mut problems, &mut report);
    // Never inspect destinations through a rejected directory symlink.
    problems.extend(occupied(&moves, &blocked, &mut report));
    if problems.is_empty() {
        return Ok(());
    }
    let hidden = problems.len().saturating_sub(REPORT_LIMIT);
    problems.truncate(REPORT_LIMIT);
    if hidden > 0 {
        problems.push(format!("and {hidden} more"));
    }
    bail!(
        "unsafe plan, nothing was changed:\n  {}",
        problems.join("\n  ")
    )
}

fn annotate<'a>(
    report: &mut impl FnMut(&Path, &str),
    paths: impl IntoIterator<Item = &'a Path>,
    message: String,
) -> String {
    for path in paths {
        report(path, &message);
    }
    message
}

type Required<'a> = BTreeMap<&'a Path, Vec<&'a Path>>;
fn required_by<'a>(moves: &Destinations<'a>) -> Required<'a> {
    let mut directories = Required::new();
    for (&src, &dst) in moves {
        if src.parent() != dst.parent()
            && let Some(parent) = dst.parent()
        {
            directories.entry(parent).or_default().push(src);
        }
    }
    directories
}

/// The problems that follow from the plan alone, without looking at the disk.
/// `moves` maps every source to its final destination.
fn conflicts(moves: &Destinations<'_>, report: &mut impl FnMut(&Path, &str)) -> Vec<String> {
    let mut problems = Vec::new();

    // Two sources with one destination: the second rename replaces the first file.
    let mut claimed: BTreeMap<&Path, &Path> = BTreeMap::new();
    for (src, dst) in moves {
        if let Some(first) = claimed.insert(dst, src) {
            problems.push(annotate(
                report,
                [first, *src],
                format!(
                    "{} and {} would both become {}",
                    quoted(first),
                    quoted(src),
                    quoted(dst)
                ),
            ));
        }
    }

    // An output cannot also serve as a directory, and moving a directory
    // away would invalidate any destination below it.
    for (parent, mut sources) in required_by(moves) {
        if let Some(path) = parent
            .ancestors()
            .find(|path| claimed.contains_key(path) || moves.contains_key(path))
        {
            sources.extend(claimed.get(path).copied());
            if moves.contains_key(path) {
                sources.push(path);
            }
            problems.push(annotate(
                report,
                sources,
                format!(
                    "{} is needed as a directory but is also a planned source or destination",
                    quoted(path)
                ),
            ));
        }
    }

    // A destination that is itself renamed: whether its file survives depends
    // on the order of execution. This covers chains and swaps.
    for (src, dst) in moves {
        if src != dst && moves.contains_key(dst) {
            problems.push(annotate(
                report,
                [*src, *dst],
                format!(
                    "{} would become {}, which the plan also renames",
                    quoted(src),
                    quoted(dst)
                ),
            ));
        }
    }

    // A source inside another source: renaming the outer one first moves the
    // inner one away from the path the plan has for it.
    for src in moves.keys() {
        if let Some(outer) = src
            .ancestors()
            .skip(1)
            .find(|outer| moves.contains_key(*outer))
        {
            problems.push(annotate(
                report,
                [*src, outer],
                format!(
                    "{} is inside {}, which the plan also renames",
                    quoted(src),
                    quoted(outer)
                ),
            ));
        }
    }
    problems
}

/// Only a changed parent (the date folder) is created by execution. Check
/// each once, without following symbolic links out of the selected root.
fn blocked_directories<'a>(
    directories: &Required<'a>,
    problems: &mut Vec<String>,
    report: &mut impl FnMut(&Path, &str),
) -> BTreeSet<&'a Path> {
    let mut blocked = BTreeSet::new();
    for (&dir, sources) in directories {
        let problem = match dir.symlink_metadata() {
            Ok(meta) if meta.is_dir() => continue,
            Ok(meta) if meta.is_symlink() => {
                format!("required directory {} is a symbolic link", quoted(dir))
            }
            Ok(_) => format!("{} exists but is not a directory", quoted(dir)),
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => format!("cannot inspect required directory {}: {error}", quoted(dir)),
        };
        problems.push(annotate(report, sources.iter().copied(), problem));
        blocked.insert(dir);
    }
    blocked
}

/// The destinations that already exist on disk and belong to another file.
/// A destination the plan also renames is reported by [`conflicts`] instead.
fn occupied(
    moves: &Destinations<'_>,
    blocked: &BTreeSet<&Path>,
    report: &mut impl FnMut(&Path, &str),
) -> Vec<String> {
    moves
        .iter()
        .filter(|(_, dst)| !dst.parent().is_some_and(|dir| blocked.contains(dir)))
        .filter(|(src, dst)| !moves.contains_key(*dst) && is_other_file(src, dst))
        .map(|(src, dst)| {
            annotate(
                report,
                [*src, *dst],
                format!(
                    "{} would overwrite {}, which already exists",
                    quoted(src),
                    quoted(dst)
                ),
            )
        })
        .collect()
}

/// Whether `dst` exists and is not `src` itself. On a case-insensitive
/// filesystem a rename that only changes case finds its own file at `dst`.
fn is_other_file(src: &Path, dst: &Path) -> bool {
    // `symlink_metadata` so that a dangling symbolic link counts as existing.
    dst.symlink_metadata().is_ok() && !same_file::is_same_file(src, dst).unwrap_or(false)
}

fn quoted(path: &Path) -> String {
    format!("`{}`", path.display())
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;
    fn moves<'a>(pairs: &[(&'a str, &'a str)]) -> Destinations<'a> {
        pairs
            .iter()
            .map(|&(src, dst)| (Path::new(src), Path::new(dst)))
            .collect()
    }

    #[test]
    fn distinct_free_destinations_have_no_conflicts() {
        let plan = moves(&[("a", "x"), ("b", "y"), ("dir/c", "dir/z")]);
        assert_eq!(conflicts(&plan, &mut |_, _| {}), Vec::<String>::new());
    }

    #[test]
    fn a_shared_destination_is_a_conflict() {
        let plan = moves(&[("a", "x"), ("b", "x"), ("c", "x")]);
        assert_eq!(
            conflicts(&plan, &mut |_, _| {}),
            [
                "`a` and `b` would both become `x`",
                "`b` and `c` would both become `x`"
            ]
        );
    }

    #[test]
    fn a_required_directory_cannot_be_an_output_or_a_moving_source() {
        for other in [("x", "day"), ("day", "new")] {
            let plan = moves(&[("a", "day/renamed"), other]);
            assert!(
                conflicts(&plan, &mut |_, _| {})
                    .iter()
                    .any(|problem| problem.contains("`day` is needed as a directory"))
            );
        }
    }

    #[test]
    fn a_chain_is_a_conflict() {
        let plan = moves(&[("a", "b"), ("b", "c")]);
        assert_eq!(
            conflicts(&plan, &mut |_, _| {}),
            ["`a` would become `b`, which the plan also renames"]
        );
    }

    #[test]
    fn a_swap_is_a_conflict_in_both_directions() {
        let plan = moves(&[("a", "b"), ("b", "a")]);
        assert_eq!(
            conflicts(&plan, &mut |_, _| {}),
            [
                "`a` would become `b`, which the plan also renames",
                "`b` would become `a`, which the plan also renames"
            ]
        );
    }

    #[test]
    fn a_source_inside_another_source_is_a_conflict() {
        let plan = moves(&[("dir", "new"), ("dir/sub/file", "dir/sub/other")]);
        assert_eq!(
            conflicts(&plan, &mut |_, _| {}),
            ["`dir/sub/file` is inside `dir`, which the plan also renames"]
        );
    }

    #[test]
    fn a_file_that_stays_where_it_is_does_not_conflict_with_itself() {
        let plan = moves(&[("2024-02-29/a.jpg", "2024-02-29/a.jpg")]);
        assert_eq!(conflicts(&plan, &mut |_, _| {}), Vec::<String>::new());
    }

    #[test]
    fn an_existing_destination_is_occupied_unless_it_is_the_source() {
        let root = tempfile::tempdir().unwrap();
        let at = |name: &str| root.path().join(name);
        for name in ["a", "taken"] {
            std::fs::write(at(name), "").unwrap();
        }
        let (src, dst) = (at("a"), at("free"));
        let free = Destinations::from([(src.as_path(), dst.as_path())]);
        assert_eq!(
            occupied(&free, &BTreeSet::new(), &mut |_, _| {}),
            Vec::<String>::new()
        );
        let (src, dst) = (at("a"), at("a"));
        let stays = Destinations::from([(src.as_path(), dst.as_path())]);
        assert_eq!(
            occupied(&stays, &BTreeSet::new(), &mut |_, _| {}),
            Vec::<String>::new()
        );
        let (src, dst) = (at("a"), at("taken"));
        let taken = Destinations::from([(src.as_path(), dst.as_path())]);
        assert_eq!(occupied(&taken, &BTreeSet::new(), &mut |_, _| {}).len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_dangling_symbolic_link_occupies_its_name() {
        let root = tempfile::tempdir().unwrap();
        let at = |name: &str| root.path().join(name);
        std::fs::write(at("a"), "").unwrap();
        std::os::unix::fs::symlink(at("nowhere"), at("link")).unwrap();
        let (src, dst) = (at("a"), at("link"));
        let plan = Destinations::from([(src.as_path(), dst.as_path())]);
        assert_eq!(occupied(&plan, &BTreeSet::new(), &mut |_, _| {}).len(), 1);
    }

    #[test]
    fn long_reports_are_cut_short() {
        let mut plan = Plan::new();
        for index in 0..15 {
            let path = PathBuf::from("same");
            plan.insert(PathBuf::from(format!("file{index:02}")), path, None);
        }
        let mut affected = BTreeSet::new();
        let error = inspect(&plan, |p, _| {
            affected.insert(p.to_owned());
        })
        .unwrap_err()
        .to_string();
        assert_eq!(affected.len(), 15);
        assert_eq!(error.lines().count(), 12, "{error}");
        assert!(error.ends_with("\n  and 4 more"), "{error}");
    }
}
