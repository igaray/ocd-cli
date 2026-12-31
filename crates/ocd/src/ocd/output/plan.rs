//! Text views of a borrowed plan.
use crate::ocd::plan::{ChangeKind, Plan, PlannedChange};
use std::path::Path;

/// Keep the directory-only display for pure moves. A combined change must
/// show the new filename too.
fn describe<'a>(src: &Path, change: &'a PlannedChange) -> (&'static str, &'a Path) {
    let dst = change.destination.as_path();
    match change.kind(src) {
        ChangeKind::Rename => ("rename", dst),
        ChangeKind::Move => ("move", dst.parent().unwrap_or(dst)),
        ChangeKind::MoveAndRename => ("move and rename", dst),
    }
}

/// One line per action, with source names padded to the same width.
pub(super) fn render_short(plan: &Plan) -> String {
    let width = plan
        .changes
        .keys()
        .map(|src| path_length(src))
        .max()
        .unwrap_or(0);
    let lines: Vec<String> = plan
        .changes
        .iter()
        .map(|(src, action)| {
            let (verb, dst) = describe(src, action);
            let (src, dst) = (src.display(), dst.display());
            format!("{verb} {src:<width$} to {dst}")
        })
        .collect();
    text_of(&lines)
}

/// A block of lines per action, under a `Plan:` heading.
pub(super) fn render_long(plan: &Plan) -> String {
    let mut lines = vec!["-".repeat(80), "Plan:".to_string()];
    for (src, action) in plan.changes.iter() {
        let (verb, dst) = describe(src, action);
        lines.push(format!("  {verb}"));
        if let Some(source) = action.date_source {
            lines.push(format!("    * date source: {source:?}"));
        }
        let marker = if action.kind(src) == ChangeKind::Rename {
            '+'
        } else {
            '>'
        };
        lines.push(format!("    - {}", src.display()));
        lines.push(format!("    {marker} {}", dst.display()));
    }
    text_of(&lines)
}

/// The lines as one text, each ended by a newline.
fn text_of(lines: &[String]) -> String {
    let mut text = lines.join("\n");
    if !lines.is_empty() {
        text.push('\n');
    }
    text
}

/// The number of characters `path` takes when displayed.
fn path_length(path: &Path) -> usize {
    path.display().to_string().chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ocd::date::DateSource;
    use std::path::PathBuf;

    fn rename(plan: &mut Plan, src: &str, dst: &str) {
        let path = PathBuf::from(dst);
        plan.insert(PathBuf::from(src), path, None);
    }

    fn move_to(plan: &mut Plan, src: &str, dir: &str) {
        let dst = Path::new(dir).join(Path::new(src).file_name().unwrap());
        plan.insert(PathBuf::from(src), dst, Some(DateSource::Path));
    }

    #[test]
    fn an_empty_plan_renders_no_short_lines() {
        assert_eq!(render_short(&Plan::new()), "");
    }

    #[test]
    fn short_rendering_pads_sources_in_insertion_order() {
        let mut plan = Plan::new();
        move_to(&mut plan, "./long name.jpg", "./2024-02-29");
        move_to(&mut plan, "./b.jpg", "./2021-03-03");
        rename(&mut plan, "./a.txt", "./c.txt");
        assert_eq!(
            render_short(&plan),
            "move ./long name.jpg to ./2024-02-29\n\
             move ./b.jpg         to ./2021-03-03\n\
             rename ./a.txt         to ./c.txt\n"
        );
    }

    #[test]
    fn combined_changes_show_the_complete_target_and_omit_identities() {
        let mut plan = Plan::new();
        plan.insert("./same".into(), "./same".into(), Some(DateSource::Path));
        plan.insert(
            "./A.jpg".into(),
            "./day/a.jpg".into(),
            Some(DateSource::Exif),
        );
        assert_eq!(
            render_short(&plan),
            "move and rename ./A.jpg to ./day/a.jpg\n"
        );
        let rule = "-".repeat(80);
        assert_eq!(
            render_long(&plan),
            format!(
                "{rule}\nPlan:\n  move and rename\n    * date source: Exif\n    - ./A.jpg\n    > ./day/a.jpg\n"
            )
        );
    }

    #[test]
    fn column_widths_count_characters_not_bytes() {
        let mut plan = Plan::new();
        rename(&mut plan, "é", "x");
        rename(&mut plan, "ab", "y");
        assert_eq!(render_short(&plan), "rename é  to x\nrename ab to y\n");
    }

    #[test]
    fn long_rendering_lists_each_action_under_a_heading() {
        let mut plan = Plan::new();
        rename(&mut plan, "./a.txt", "./c.txt");
        move_to(&mut plan, "./b.jpg", "./2021-03-03");
        let rule = "-".repeat(80);
        let expected = format!(
            "{rule}\nPlan:\n  rename\n    - ./a.txt\n    + ./c.txt\n  move\n    \
             * date source: Path\n    - ./b.jpg\n    > ./2021-03-03\n"
        );
        assert_eq!(render_long(&plan), expected);
    }
}
