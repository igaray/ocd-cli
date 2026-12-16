//! Text views of a borrowed plan.
use crate::ocd::plan::{Action, Plan};
use std::path::Path;

/// One line per action, with sources and destinations in aligned columns.
pub(super) fn render_short(plan: &Plan) -> String {
    let widest = |lengths: &mut dyn Iterator<Item = usize>| lengths.max().unwrap_or(0);
    let msl = widest(&mut plan.actions.keys().map(|src| path_length(src)));
    let mdl = widest(
        &mut plan
            .actions
            .values()
            .map(|action| path_length(action.path())),
    );
    let lines: Vec<String> = plan
        .actions
        .iter()
        .map(|(src, action)| {
            let verb = match action {
                Action::Move { .. } => "moved to",
                Action::Rename { .. } => "renamed to",
            };
            let (src, dst) = (src.display(), action.path().display());
            format!("{src:<msl$} {verb} {dst:<mdl$}")
        })
        .collect();
    text_of(&lines)
}

/// A block of lines per action, under a `Result:` heading.
pub(super) fn render_long(plan: &Plan) -> String {
    let mut lines = vec!["-".repeat(80), "Result:".to_string()];
    for (src, action) in &plan.actions {
        match action {
            Action::Move { date_source, path } => {
                lines.push("  move".to_string());
                lines.push(format!("    * date source: {date_source:?}"));
                lines.push(format!("    - {}", src.display()));
                lines.push(format!("    > {}", path.display()));
            }
            Action::Rename { path } => {
                lines.push("  rename".to_string());
                lines.push(format!("    - {}", src.display()));
                lines.push(format!("    + {}", path.display()));
            }
        }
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
        plan.insert(PathBuf::from(src), Action::Rename { path });
    }

    fn move_to(plan: &mut Plan, src: &str, dir: &str) {
        let action = Action::Move {
            date_source: Some(DateSource::Path),
            path: PathBuf::from(dir),
        };
        plan.insert(PathBuf::from(src), action);
    }

    #[test]
    fn an_empty_plan_renders_no_short_lines() {
        assert_eq!(render_short(&Plan::new()), "");
    }

    #[test]
    fn short_rendering_aligns_both_columns_in_source_order() {
        let mut plan = Plan::new();
        move_to(&mut plan, "./long name.jpg", "./2024-02-29");
        move_to(&mut plan, "./b.jpg", "./2021-03-03");
        rename(&mut plan, "./a.txt", "./c.txt");
        assert_eq!(
            render_short(&plan),
            "./a.txt         renamed to ./c.txt     \n\
             ./b.jpg         moved to ./2021-03-03\n\
             ./long name.jpg moved to ./2024-02-29\n"
        );
    }

    #[test]
    fn column_widths_count_characters_not_bytes() {
        let mut plan = Plan::new();
        rename(&mut plan, "é", "x");
        rename(&mut plan, "ab", "y");
        assert_eq!(render_short(&plan), "ab renamed to y\né  renamed to x\n");
    }

    #[test]
    fn long_rendering_lists_each_action_under_a_heading() {
        let mut plan = Plan::new();
        rename(&mut plan, "./a.txt", "./c.txt");
        move_to(&mut plan, "./b.jpg", "./2021-03-03");
        let rule = "-".repeat(80);
        let expected = format!(
            "{rule}\nResult:\n  rename\n    - ./a.txt\n    + ./c.txt\n  move\n    \
             * date source: Some(Path)\n    - ./b.jpg\n    > ./2021-03-03\n"
        );
        assert_eq!(render_long(&plan), expected);
    }
}
