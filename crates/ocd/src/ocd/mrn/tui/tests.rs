mod diff;
mod history;
use super::{Action, App, Event, MassRenameArgs};
use clap::Parser;
use std::{fs, time::Duration};

#[derive(Parser)]
struct Cli {
    #[command(flatten)]
    args: MassRenameArgs,
}

fn app(rule: &str) -> (tempfile::TempDir, App) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("Example.txt"), "test").unwrap();
    let mut config = Cli::parse_from(["mrn", rule]).args;
    dir.path().clone_into(&mut config.traversal.dir);
    let mut app = App::new(&config);
    app.visible = true;
    (dir, app)
}

fn ready(app: &mut App) {
    for _ in 0..500 {
        if app.receive().unwrap() {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("preview timed out")
}

#[test]
fn edits_invalidate_pending_or_ready_plans() {
    let (_dir, mut app) = app("s l");
    app.edit(Event::Paste(",s u".into()));
    assert!(matches!(app.enter().unwrap(), Action::Stay));
    ready(&mut app);
    assert!(matches!(app.enter().unwrap(), Action::Apply));
    app.edit(Event::Paste(",r".into()));
    assert!(matches!(app.enter().unwrap(), Action::Stay));
    ready(&mut app);
    assert!(app.preview.as_ref().unwrap().error.is_some());
    assert!(matches!(app.enter().unwrap(), Action::Stay));
}

#[test]
fn changes_after_review_require_a_new_preview() {
    for file in ["Example.txt", "new.txt"] {
        let (dir, mut app) = app("p '{X}' 'new'");
        ready(&mut app);
        assert!(app.preview.as_ref().unwrap().error.is_none());
        fs::write(dir.path().join(file), "changed contents").unwrap();
        assert!(matches!(app.enter().unwrap(), Action::Stay));
        assert!(app.preview.as_ref().unwrap().error.is_some());
    }
}

#[test]
fn unchanged_random_draw_survives_edit_and_multiline_paste_is_blocked() {
    let (_dir, mut app) = app("p '{X}' '{rng}'");
    ready(&mut app);
    let (_, first, _) = app.pair(app.files().first().unwrap());
    app.edit(Event::Paste(",s l".into()));
    ready(&mut app);
    let (_, second, _) = app.pair(app.files().first().unwrap());
    assert_eq!(first, second);
    app.edit(Event::Paste("s l\ns u\n".into()));
    assert!(app.diagnostic().is_some());
    assert!(matches!(app.enter().unwrap(), Action::Stay));
}

#[test]
fn pending_and_invalid_edits_keep_last_valid_names_without_authorizing_them() {
    let (_dir, mut app) = app("s u");
    ready(&mut app);
    let pair = app.pair(app.files().first().unwrap());
    assert_eq!(pair.1, "EXAMPLE.txt");
    let assert_retained = |app: &mut App| {
        assert_eq!(app.pair(app.files().first().unwrap()), pair);
        assert!(matches!(app.enter().unwrap(), Action::Stay));
    };
    for edit in [",r", " d"] {
        app.edit(Event::Paste(edit.into()));
        assert_retained(&mut app);
        ready(&mut app);
        assert_retained(&mut app);
    }
    app.edit(Event::Paste(" s,s l".into()));
    ready(&mut app);
    assert_eq!(app.pair(app.files().first().unwrap()).1, "example.txt");
    assert!(matches!(app.enter().unwrap(), Action::Apply));
}

#[test]
fn invalid_or_unsafe_results_never_replace_a_valid_preview_across_edits() {
    let (dir, mut app) = app("s l");
    ready(&mut app);
    fs::write(dir.path().join("taken.txt"), "occupied").unwrap();
    app.edit(Event::Paste(",p '{X}' 'taken'".into()));
    ready(&mut app);
    assert_eq!(app.pair(app.files().first().unwrap()).1, "example.txt");
    assert!(app.preview.as_ref().unwrap().error.is_some());
    app.refresh(true);
    ready(&mut app);
    assert!(app.last_good.is_none());
    assert!(!app.pair(app.files().first().unwrap()).2);
}

fn bar(app: &App) -> String {
    app.status(110).unwrap().to_string()
}

#[test]
fn fixed_fields_stay_put_and_errors_use_a_dialog() {
    let (_dir, mut app) = app("s l");
    let pending = bar(&app);
    assert!(pending.contains("CHECKING"));
    ready(&mut app);
    let valid = bar(&app);
    assert!(valid.starts_with("READY    CHANGES: 1    FILE "));
    app.edit(Event::Paste(",r".into()));
    ready(&mut app);
    let invalid = bar(&app);
    assert!(invalid.contains("ERROR"));
    assert!(!invalid.contains("CHANGES:"));
    assert!(!invalid.contains("too early"));
    for field in ["FILE", "SORT:"] {
        assert_eq!(pending.find(field), valid.find(field));
        assert_eq!(valid.find(field), invalid.find(field));
    }
}

#[test]
fn f2_opens_the_error_dialog_and_question_mark_is_text() {
    let (_dir, mut app) = app("s l,r");
    ready(&mut app);
    app.input(key(super::KeyCode::Char('?'))).unwrap();
    assert_eq!(app.editor.text, "s l,r?");
    ready(&mut app);
    app.input(key(super::KeyCode::F(3))).unwrap();
    app.input(key(super::KeyCode::F(2))).unwrap();
    assert!(matches!(app.dialog, Some(super::Dialog::Diagnostic)));
}

#[test]
fn optional_slots_and_root_are_independent_of_the_change_count() {
    let (_dir, mut app) = app("s t");
    ready(&mut app);
    app.config.traversal.dir = "/long/root/abcdefghijklmnopqrstuvwxyz".into();
    let plain = bar(&app);
    assert!(!plain.contains("FILTER:"));
    assert!(!plain.contains("CHANGES:"));
    assert!(plain.ends_with("xyz"));
    app.config.glob = Some("*.txt".into());
    app.config.execution.git = true;
    app.config.execution.undo = true;
    app.config.execution.dry_run = true;
    let enabled = bar(&app);
    assert!(enabled.contains("FILTER: *.txt"));
    assert!(enabled.contains("GIT UNDO DRY"));
    assert_eq!(plain.find("SORT: EXT ↑"), enabled.find("SORT: EXT ↑"));
    assert!(app.status(80).is_some());
    assert!(app.status(40).is_none());
}

#[test]
fn paste_strips_one_line_ending_without_submitting_or_trimming_spaces() {
    for ending in ["\n", "\r", "\r\n"] {
        let (_dir, mut app) = app("");
        let action = app.input(Event::Paste(format!("s l {ending}"))).unwrap();
        assert!(matches!(action, Action::Stay));
        assert_eq!(app.editor.text, "s l ");
        ready(&mut app);
        assert!(app.diagnostic().is_none());
        app.edit(Event::Paste(format!("s u{ending}{ending}")));
        assert!(app.diagnostic().is_some());
        assert_eq!(app.editor.text, "s l ");
    }
}

fn key(code: super::KeyCode) -> Event {
    Event::Key(super::KeyEvent::new(code, super::KeyModifiers::NONE))
}

#[test]
fn f2_tracks_validation_and_opens_directly_from_paths() {
    use super::KeyCode::F;
    let (_dir, mut app) = app("s l");
    press(&mut app, F(2));
    assert!(screen(&mut app).contains("checking program"));
    ready(&mut app);
    assert!(screen(&mut app).contains("valid program"));
    press(&mut app, F(3));
    press(&mut app, F(2));
    assert!(screen(&mut app).contains("valid program"));
    assert_eq!(app.editor.text, "s l");
}

fn screen(app: &mut App) -> String {
    sized(app, 100, 24)
}

fn sized(app: &mut App, width: u16, height: u16) -> String {
    let backend = ratatui::backend::TestBackend::new(width, height);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();
    terminal
        .backend()
        .buffer()
        .content()
        .chunks(usize::from(width))
        .map(|row| {
            row.iter()
                .map(ratatui::buffer::Cell::symbol)
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn path_dialog_aligns_current_and_retained_names() {
    let (_dir, mut app) = app("s u");
    ready(&mut app);
    app.dialog = Some(super::Dialog::Details);
    let shown = screen(&mut app);
    assert!(shown.contains("Original    Example.txt"));
    assert!(shown.contains("Final       EXAMPLE.txt"));
    app.edit(Event::Paste(",r".into()));
    ready(&mut app);
    assert!(screen(&mut app).contains("Last valid  EXAMPLE.txt"));
}

#[test]
fn error_dialog_points_to_missing_operand_without_byte_offsets() {
    let (_dir, mut app) = app("s l,r");
    ready(&mut app);
    app.input(key(super::KeyCode::F(2))).unwrap();
    let shown = screen(&mut app);
    assert!(shown.contains("the rules end too early"));
    assert!(!shown.contains("rules:1:"));
    assert!(!shown.contains("1 │"));
    assert!(shown.contains("│s l,r"));
    assert!(shown.contains("╰─ expected text"));
    assert!(!shown.contains("(byte"));
}

#[test]
fn long_eof_diagnostic_routes_the_pointer_back_to_the_label() {
    let (_dir, mut app) = app(&format!("{}r", "s l,".repeat(50)));
    ready(&mut app);
    app.input(key(super::KeyCode::F(2))).unwrap();
    let shown = screen(&mut app);
    assert!(shown.contains("│…"));
    assert!(shown.contains(",r │"));
    assert!(shown.contains(&format!("│{}││", " ".repeat(95))));
    assert!(shown.contains(&format!("│╭{}╯│", "─".repeat(94))));
    assert!(shown.contains("│╰─ expected text"));
}

#[test]
fn sorting_preserves_the_collection_and_random_draws_by_source() {
    let (dir, mut app) = app("p '{X}' '{1}-{rng}-{sng}'");
    ready(&mut app);
    fs::write(dir.path().join("Other.txt"), "second").unwrap();
    app.refresh(true);
    ready(&mut app);
    let first = app.files().first().unwrap().clone();
    let before = app.pair(&first).1;
    fs::write(dir.path().join("NotSelected.txt"), "third").unwrap();
    app.config.ordering.reverse = true;
    app.refresh(false);
    ready(&mut app);
    assert_eq!(app.files().len(), 2);
    assert_eq!(app.files().last(), Some(&first));
    let after = app.pair(&first).1;
    assert_ne!(before, after);
    assert_eq!(
        before.rsplit_once('-').unwrap().0,
        after.rsplit_once('-').unwrap().0
    );
}

fn press(app: &mut App, code: super::KeyCode) {
    assert!(matches!(app.input(key(code)).unwrap(), Action::Stay));
}

fn tabs(app: &mut App, n: usize) {
    for _ in 0..n {
        press(app, super::KeyCode::Tab);
    }
}

#[test]
fn panel_closes_without_altering_program_or_preview() {
    use super::KeyCode::{Esc, F, Left};
    let (_dir, mut app) = app("s l");
    ready(&mut app);
    press(&mut app, Left);
    let revision = app.revision;
    press(&mut app, F(1));
    let shown = screen(&mut app);
    assert!(shown.contains("Directory"));
    assert!(!shown.contains("Directory    ["));
    assert!(shown.contains("( ) Depth  3"));
    assert!(shown.contains("(*) Files"));
    assert!(shown.contains("[x] Natural sorting"));
    press(&mut app, Esc);
    assert_eq!(app.revision, revision);
    assert_eq!(app.editor.cursor, 2);
    assert_eq!(app.editor.text, "s l");
}

#[test]
fn disabling_dry_run_and_enabling_undo_keeps_the_reviewed_plan() {
    use super::KeyCode::{Char, Down, Enter, F};
    let (dir, mut app) = app("p '{X}' '{rng}'");
    app.config.execution.dry_run = true;
    ready(&mut app);
    let original = app.pair(app.files().first().unwrap());
    let revision = app.revision;
    press(&mut app, F(1));
    press(&mut app, Char('e'));
    for code in [Char(' '), Down, Down, Char(' '), Enter] {
        press(&mut app, code);
    }
    assert!(!app.config.execution.dry_run && app.config.execution.undo);
    assert_eq!(app.revision, revision);
    assert_eq!(app.pair(app.files().first().unwrap()), original);
    assert!(dir.path().join("Example.txt").exists());
    assert!(matches!(app.enter().unwrap(), Action::Apply));
}

#[test]
fn invalid_filter_stays_in_draft_and_disabled_controls_are_skipped() {
    use super::KeyCode::{Char, Enter, Esc, F, Tab};
    let (_dir, mut app) = app("s l");
    ready(&mut app);
    for code in [F(1), Tab, Char('['), Enter] {
        press(&mut app, code);
    }
    assert!(screen(&mut app).contains("ERROR"));
    assert!(app.config.glob.is_none());
    press(&mut app, Esc);
    press(&mut app, F(1));
    press(&mut app, Tab);
    app.input(Event::Paste("*.txt".into())).unwrap();
    tabs(&mut app, 3);
    press(&mut app, Char(' '));
    press(&mut app, Enter);
    ready(&mut app);
    assert!(app.config.execution.dry_run);
    assert_eq!(app.config.glob.as_deref(), Some("*.txt"));
}

#[test]
fn reset_is_a_draft_until_accepted_and_restores_launch_options() {
    use super::KeyCode::{BackTab, Char, Enter, Esc, F};
    let (_dir, mut app) = app("s l");
    ready(&mut app);
    press(&mut app, F(1));
    press(&mut app, Char('e'));
    press(&mut app, Char(' '));
    press(&mut app, Enter);
    assert!(app.config.execution.dry_run);
    for action in [Esc, Enter] {
        for code in [F(1), BackTab, Char(' ')] {
            press(&mut app, code);
        }
        assert!(app.config.execution.dry_run);
        press(&mut app, action);
        assert_eq!(app.config.execution.dry_run, action == Esc);
    }
}

#[test]
fn depth_must_be_positive_and_inactive_extensions_survive_reopening() {
    use super::KeyCode::{Down, Enter, F, Up};
    let (_dir, mut app) = app("s l");
    ready(&mut app);
    press(&mut app, F(1));
    tabs(&mut app, 2);
    app.input(Event::Paste(".txt,JPG".into())).unwrap();
    tabs(&mut app, 1);
    press(&mut app, Down);
    tabs(&mut app, 1);
    press(&mut app, Up);
    app.input(key(super::KeyCode::Backspace)).unwrap();
    app.input(Event::Paste("0".into())).unwrap();
    press(&mut app, Enter);
    assert!(screen(&mut app).contains("Depth must be a positive integer"));
    press(&mut app, super::KeyCode::Backspace);
    app.input(Event::Paste("2".into())).unwrap();
    press(&mut app, Enter);
    ready(&mut app);
    assert_eq!(app.config.extensions, Vec::<String>::new());
    assert_eq!(app.config.traversal.max_depth.unwrap().get(), 2);
    press(&mut app, F(1));
    tabs(&mut app, 2);
    press(&mut app, Up);
    press(&mut app, Enter);
    ready(&mut app);
    assert_eq!(app.config.extensions, ["txt", "JPG"]);
}

#[test]
fn letters_are_literal_in_fields_and_jump_to_groups_elsewhere() {
    use super::KeyCode::{Char, Enter, F, Tab};
    let (_dir, mut app) = app("s l");
    ready(&mut app);
    for code in [
        F(1),
        Tab,
        Tab,
        Char('s'),
        Char('t'),
        Char('e'),
        Char('r'),
        Char('o'),
        Char('p'),
        Tab,
        Char('E'),
        Char(' '),
        Enter,
    ] {
        press(&mut app, code);
    }
    assert_eq!(app.config.extensions, ["sterop"]);
    assert!(app.config.execution.dry_run);
}

#[test]
fn enter_accepts_even_when_reset_has_focus() {
    use super::KeyCode::{Char, Enter, F, Right, Tab};
    let (_dir, mut app) = app("s l");
    ready(&mut app);
    for code in [F(1), Char('e'), Char(' '), Char('p'), Tab, Right, Enter] {
        press(&mut app, code);
    }
    assert!(app.panel.is_none());
    assert!(app.config.execution.dry_run);
}

#[test]
fn help_allows_program_edits_without_applying() {
    use super::KeyCode::{End, Enter, Esc, F, Home, PageDown};
    let (_dir, mut app) = app("s u");
    ready(&mut app);
    let revision = app.revision;
    press(&mut app, F(5));
    assert!(screen(&mut app).contains("MRN INSTRUCTIONS"));
    press(&mut app, PageDown);
    assert!(screen(&mut app).contains("PATTERNS"));
    app.input(Event::Key(super::KeyEvent::new(
        End,
        super::KeyModifiers::CONTROL,
    )))
    .unwrap();
    assert!(screen(&mut app).contains("REORDER IN F4"));
    app.input(Event::Key(super::KeyEvent::new(
        Home,
        super::KeyModifiers::CONTROL,
    )))
    .unwrap();
    assert!(screen(&mut app).contains("MRN INSTRUCTIONS"));
    press(&mut app, Enter);
    assert_eq!(app.revision, revision);
    app.input(Event::Paste(",s".into())).unwrap();
    press(&mut app, super::KeyCode::Char(' '));
    press(&mut app, super::KeyCode::Char('l'));
    assert!(screen(&mut app).contains("› s u,s l"));
    press(&mut app, Esc);
    assert!(app.help.is_none());
    assert_eq!(app.editor.text, "s u,s l");
    assert_ne!(app.revision, revision);
}

#[test]
fn help_returns_to_the_options_draft() {
    use super::KeyCode::{Char, F};
    let (_dir, mut app) = app("s u");
    for code in [F(1), Char('e'), Char(' '), F(5)] {
        press(&mut app, code);
    }
    assert!(screen(&mut app).contains("MRN Help"));
    press(&mut app, F(5));
    assert!(screen(&mut app).contains("[x] Dry run"));
    assert!(!app.config.execution.dry_run);
}

#[test]
fn execution_replaces_only_the_status_row() {
    let (_dir, mut app) = app("s u");
    ready(&mut app);
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    terminal.draw(|f| app.render(f)).unwrap();
    let before = terminal.backend().buffer().clone();
    for (done, label) in [(0, "0/2    0%"), (1, "1/2   50%"), (2, "2/2  100%")] {
        terminal.draw(|f| app.render_progress(f, done, 2)).unwrap();
        let after = terminal.backend().buffer();
        for (i, (old, new)) in before
            .content()
            .chunks(80)
            .zip(after.content().chunks(80))
            .enumerate()
        {
            if i == 22 {
                let line = new
                    .iter()
                    .map(ratatui::buffer::Cell::symbol)
                    .collect::<String>();
                assert!(line.starts_with(&format!("APPLYING {label}")));
                assert_eq!(line.contains('█'), done > 0);
                assert_eq!(line.contains('─'), done < 2);
            } else {
                assert_eq!(old, new);
            }
        }
    }
}

#[test]
fn directory_selection_accepts_options_but_navigation_does_not() {
    use super::KeyCode::{End, Enter, Esc, F, Left};
    let (dir, mut app) = app("s l");
    ready(&mut app);
    let child = dir.path().join("Next");
    std::fs::create_dir(&child).unwrap();
    std::fs::write(child.join("Second.txt"), "test").unwrap();
    for code in [F(1), Enter, End, Enter, Left, Esc] {
        press(&mut app, code);
    }
    assert!(app.panel.is_none());
    assert_eq!(app.config.traversal.dir, dir.path());
    for code in [F(1), Enter, End, Enter, Enter] {
        press(&mut app, code);
    }
    assert!(app.panel.is_none());
    ready(&mut app);
    assert_eq!(app.config.traversal.dir, child);
    assert!(screen(&mut app).contains("Second.txt"));
    assert!(child.join("Second.txt").exists());
}

#[test]
fn completed_plan_stays_read_only_until_a_fresh_scan() {
    use super::KeyCode::{Char, End, Enter, F};
    let (dir, mut app) = app("i 0 'X'");
    let child = dir.path().join("Next");
    std::fs::create_dir(&child).unwrap();
    std::fs::write(child.join("Other.txt"), "test").unwrap();
    ready(&mut app);
    app.reviewed_plan()
        .unwrap()
        .execute(&mut crate::ocd::journal::Journal::default())
        .unwrap();
    app.completed = true;
    assert!(screen(&mut app).contains("DONE"));
    assert!(matches!(app.enter().unwrap(), Action::Stay));
    for code in [F(1), Enter, End, Char(' ')] {
        press(&mut app, code);
    }

    assert!(app.preview.is_none());
    ready(&mut app);
    assert!(screen(&mut app).contains("XOther.txt"));
    assert!(child.join("Other.txt").exists());
    assert!(matches!(app.enter().unwrap(), Action::Apply));
}

fn filename_key(app: &mut App, c: char, modifiers: super::KeyModifiers) {
    let key = super::KeyEvent::new(super::KeyCode::Char(c), modifiers);
    assert!(matches!(app.input(Event::Key(key)).unwrap(), Action::Stay));
}

fn draft_filename(app: &mut App, text: &str) {
    press(app, super::KeyCode::F(4));
    assert!(screen(app).contains("Edit Filename"));
    filename_key(app, 'u', super::KeyModifiers::CONTROL);
    app.input(Event::Paste(text.into())).unwrap();
}

#[test]
fn corrected_input_participates_in_patterns_and_numbering_without_intermediate_moves() {
    use super::KeyCode::{Enter, F};
    let (dir, mut app) = app("p '{A}-{N}' '{sng}_{1}',s l");
    fs::write(dir.path().join("Zulu-3.txt"), "other").unwrap();
    app.refresh(true);
    ready(&mut app);
    draft_filename(&mut app, "Trip-2.jpg");
    press(&mut app, Enter);
    assert!(matches!(app.enter().unwrap(), Action::Stay));
    ready(&mut app);
    assert_eq!(app.pair(&dir.path().join("Example.txt")).1, "1_trip.jpg");
    assert_eq!(app.pair(&dir.path().join("Zulu-3.txt")).1, "2_zulu.txt");
    assert!(dir.path().join("Example.txt").exists());
    assert!(!dir.path().join("Trip-2.jpg").exists());
    press(&mut app, F(3));
    assert!(screen(&mut app).contains("Edited      Trip-2.jpg"));
}

#[test]
fn filename_only_edits_support_readline_and_reset() {
    use super::{
        KeyCode::{Enter, F},
        KeyModifiers as M,
    };
    let (dir, mut app) = app("");
    ready(&mut app);
    draft_filename(&mut app, "éclair.txt");
    filename_key(&mut app, 'b', M::ALT);
    filename_key(&mut app, 'k', M::CONTROL);
    filename_key(&mut app, 'y', M::CONTROL);
    filename_key(&mut app, 'a', M::CONTROL);
    filename_key(&mut app, 'd', M::CONTROL);
    press(&mut app, Enter);
    ready(&mut app);
    assert_eq!(app.pair(&dir.path().join("Example.txt")).1, "clair.txt");
    assert!(matches!(app.enter().unwrap(), Action::Apply));
    press(&mut app, F(4));
    assert!(screen(&mut app).contains("clair.txt"));
    filename_key(&mut app, 'r', M::CONTROL);
    press(&mut app, Enter);
    ready(&mut app);
    assert!(app.names.is_empty());
    assert!(matches!(app.enter().unwrap(), Action::Stay));
}

#[test]
fn invalid_filename_and_cancel_never_change_the_plan() {
    use super::KeyCode::{Enter, Esc};
    let (_dir, mut app) = app("s u");
    ready(&mut app);
    let revision = app.revision;
    draft_filename(&mut app, "../bad");
    press(&mut app, Enter);
    assert!(screen(&mut app).contains("ERROR"));
    press(&mut app, Esc);
    assert_eq!(app.revision, revision);
    assert!(app.names.is_empty());
}

#[test]
fn filename_collision_blocks_execution_and_rescan_discards_corrections() {
    let (dir, mut app) = app("");
    fs::write(dir.path().join("Occupied.txt"), "other").unwrap();
    app.refresh(true);
    ready(&mut app);
    draft_filename(&mut app, "Occupied.txt");
    press(&mut app, super::KeyCode::Enter);
    ready(&mut app);
    assert!(app.diagnostic().is_some());
    assert!(matches!(app.enter().unwrap(), Action::Stay));
    app.refresh(true);
    ready(&mut app);
    assert!(app.names.is_empty());
}

#[test]
fn f4_syncs_indexes_and_tokens_before_staging() {
    use super::{
        KeyCode::{BackTab, Enter, Left, Tab},
        KeyModifiers as M,
    };
    let (dir, mut app) = app("s l");
    ready(&mut app);
    draft_filename(&mut app, "Alpha Beta.jpg");
    press(&mut app, Tab);
    let display = screen(&mut app);
    assert!(display.contains("Reorder") && display.contains("␠"));
    let left = super::KeyEvent::new(Left, M::CONTROL);
    press(&mut app, super::KeyCode::End);
    app.input(Event::Key(left)).unwrap();
    assert!(screen(&mut app).contains("1 3 2"));
    press(&mut app, Tab);
    filename_key(&mut app, 'u', M::CONTROL);
    app.input(Event::Paste("3-1 3".into())).unwrap();
    assert!(screen(&mut app).contains("Beta AlphaBeta.jpg"));
    press(&mut app, BackTab);
    press(&mut app, Enter);
    ready(&mut app);
    assert_eq!(
        app.pair(&dir.path().join("Example.txt")).1,
        "beta alphabeta.jpg"
    );
    assert!(dir.path().join("Example.txt").exists());
}

#[test]
fn invalid_order_cannot_stage_the_previous_result() {
    use super::KeyCode::{BackTab, Enter, Esc};
    let (_dir, mut app) = app("");
    ready(&mut app);
    draft_filename(&mut app, "a-b.txt");
    press(&mut app, BackTab);
    app.input(Event::Paste(" 0".into())).unwrap();
    press(&mut app, Enter);
    let display = screen(&mut app);
    assert!(display.contains("ERROR") && display.contains("a-b.txt"));
    press(&mut app, Esc);
    assert!(app.names.is_empty());
}

#[test]
fn function_keys_switch_directly_between_panels() {
    use super::KeyCode::{Esc, F};
    let (_dir, mut app) = app("s z");
    ready(&mut app);
    for (number, title) in [
        (5, "MRN Help"),
        (2, "Diagnostics"),
        (3, "Details"),
        (1, "Options"),
        (4, "Edit Filename"),
        (5, "MRN Help"),
        (3, "Details"),
        (2, "Diagnostics"),
        (1, "Options"),
    ] {
        press(&mut app, F(number));
        assert!(
            screen(&mut app).contains(title),
            "F{number}: expected {title}"
        );
    }
    press(&mut app, Esc);
    assert!(app.filename.is_none() && app.panel.is_none());
    assert!(matches!(app.input(key(Esc)).unwrap(), Action::Quit));
}

#[test]
fn switching_keeps_both_drafts_private_until_accepted() {
    use super::KeyCode::{Char, Enter, Esc, F};
    let (_dir, mut app) = app("s l");
    ready(&mut app);
    let revision = app.revision;
    draft_filename(&mut app, "Other.txt");
    for code in [F(1), Char('e'), Char(' '), F(3), F(4), F(2)] {
        press(&mut app, code);
    }
    assert!(screen(&mut app).contains("valid program"));
    press(&mut app, F(1));
    assert!(screen(&mut app).contains("[x] Dry run"));
    press(&mut app, F(4));
    assert!(screen(&mut app).contains("Other.txt"));
    assert_eq!(app.revision, revision);
    assert!(!app.config.execution.dry_run);
    press(&mut app, Enter);
    ready(&mut app);
    press(&mut app, Esc);
    assert!(screen(&mut app).contains("other.txt"));
}

#[test]
fn scope_change_clears_suspended_filename_and_browser_survives_help() {
    use super::KeyCode::{Char, End, Enter, F};
    let (dir, mut app) = app("");
    std::fs::create_dir(dir.path().join("Next")).unwrap();
    ready(&mut app);
    draft_filename(&mut app, "Old.txt");
    for code in [F(1), Enter, F(5), F(1)] {
        press(&mut app, code);
    }
    assert!(screen(&mut app).contains("Select directory"));
    for code in [End, Char(' ')] {
        press(&mut app, code);
    }
    assert!(app.filename.is_none());
    assert_eq!(app.config.traversal.dir, dir.path().join("Next"));
}

#[test]
fn selecting_a_folder_validates_the_entire_options_draft() {
    use super::KeyCode::{BackTab, Char, End, Enter, F, Tab};
    let (dir, mut app) = app("s l");
    ready(&mut app);
    let child = dir.path().join("Next");
    std::fs::create_dir(&child).unwrap();
    for code in [F(1), Tab, Char('['), BackTab, Enter, End, Char(' ')] {
        press(&mut app, code);
    }
    assert!(screen(&mut app).contains("ERROR"));
    assert_eq!(app.config.traversal.dir, dir.path());
    press(&mut app, super::KeyCode::Backspace);
    press(&mut app, Enter);
    assert_eq!(app.config.traversal.dir, child);
}

#[test]
fn f4_keeps_directory_semantics_after_editing_and_resetting() {
    use super::KeyCode::{Enter, F};
    let (dir, mut app) = app("s l,em 'mp4'");
    let source = dir.path().join("Cap. 1");
    fs::create_dir(&source).unwrap();
    app.config.mode = crate::ocd::options::Mode::All;
    app.refresh(true);
    ready(&mut app);
    press(&mut app, F(4));
    assert!(screen(&mut app).contains("1 2 3 4"));
    filename_key(&mut app, 'r', super::KeyModifiers::CONTROL);
    assert!(screen(&mut app).contains("1 2 3 4"));
    filename_key(&mut app, 'u', super::KeyModifiers::CONTROL);
    app.input(Event::Paste("My.Favorite.Show".into())).unwrap();
    assert!(screen(&mut app).contains("1 2 3 4 5"));
    press(&mut app, Enter);
    ready(&mut app);
    assert_eq!(app.pair(&source).1, "my.favorite.show");
    assert_eq!(app.pair(&dir.path().join("Example.txt")).1, "example.mp4");
}

#[test]
fn details_and_diagnostics_center_their_titles_in_the_border() {
    let (_dir, mut app) = app("s l");
    ready(&mut app);
    for (key, title) in [(2, "Diagnostics · 1/1"), (3, "Details")] {
        press(&mut app, super::KeyCode::F(key));
        let shown = screen(&mut app);
        let line = shown.lines().find(|row| row.contains(title)).unwrap();
        let (left, right) = line.split_once(&format!(" {title} ")).unwrap();
        assert!(left.chars().count().abs_diff(right.chars().count()) <= 1);
    }
}

#[test]
fn minimum_screen_preserves_editor_and_options() {
    use super::KeyCode::{Char, F};
    let (_dir, mut app) = app("s l");
    ready(&mut app);
    press(&mut app, F(1));
    press(&mut app, Char('t'));
    let shown = sized(&mut app, 72, 20);
    assert!(shown.contains("╭─TRAVERSAL"));
    assert!(shown.contains("READY"));
    assert!(shown.contains("› s l"));
    assert!(shown.contains("Directories first"));
    assert!(shown.contains("Modified"));
    assert!(shown.contains("RESET"));
}

#[test]
fn undersized_screen_blocks_input_and_restores_the_draft() {
    use super::KeyCode::{Char, Enter, Esc, F};
    let (_dir, mut app) = app("s l");
    ready(&mut app);
    press(&mut app, F(1));
    assert!(sized(&mut app, 64, 18).contains("Terminal too small: 64×18. Minimum: 72×20."));
    press(&mut app, Enter);
    press(&mut app, Char('x'));
    assert!(sized(&mut app, 72, 20).contains("Options"));
    assert_eq!(app.editor.text, "s l");
    sized(&mut app, 71, 20);
    assert!(matches!(app.input(key(Esc)).unwrap(), Action::Quit));
}

#[test]
fn wide_dialogs_keep_their_anchors_and_fit_content() {
    use super::KeyCode::{Enter, F};
    let (_dir, mut app) = app("s l");
    ready(&mut app);
    for (code, top, height, width) in [
        (F(2), 1, 8, 118),
        (F(3), 1, 4, 118),
        (F(4), 1, 11, 118),
        (F(1), 1, 16, 70),
        (Enter, 1, 36, 118),
    ] {
        press(&mut app, code);
        let shown = sized(&mut app, 120, 40);
        let border = shown.lines().nth(top).unwrap();
        let start = border.chars().position(|c| c == '╭').unwrap();
        assert_eq!(start, (120 - width) / 2);
        assert_eq!(border.chars().skip(start).take(width).last(), Some('╮'));
        if code != F(4) {
            assert!(shown.lines().nth(top + height - 1).unwrap().contains('╰'));
        }
    }
}

#[test]
fn help_centers_the_reference_and_keeps_both_bottom_rows() {
    let (_dir, mut app) = app("s l");
    ready(&mut app);
    press(&mut app, super::KeyCode::F(5));
    for (width, height, start) in [(72, 20, 2), (120, 40, 24)] {
        let shown = sized(&mut app, width, height);
        assert_eq!(
            shown.lines().nth(2).unwrap().chars().position(|c| c == 'M'),
            Some(start)
        );
        assert!(shown.lines().nth(1).unwrap().contains("MRN Help"));
        assert!(shown.lines().rev().nth(1).unwrap().contains("READY"));
        assert!(shown.lines().last().unwrap().contains("› s l"));
    }
}

#[test]
fn escape_closes_all_panels_including_suspended_drafts() {
    use super::KeyCode::{Char, Enter, Esc, F};
    let (_dir, mut app) = app("s l");
    ready(&mut app);
    for number in 1..=5 {
        draft_filename(&mut app, "Other.txt");
        for code in [F(1), Char('e'), Char(' '), F(number), Esc] {
            press(&mut app, code);
        }
        assert!(app.panel.is_none() && app.filename.is_none());
        assert!(app.help.is_none() && app.dialog.is_none());
        assert!(!app.config.execution.dry_run);
        assert!(app.names.is_empty());
    }
    assert!(matches!(app.input(key(Enter)).unwrap(), Action::Apply));
}

#[test]
fn listing_frame_encloses_both_columns_and_keeps_the_footer_outside() {
    let (_dir, mut app) = app("s l");
    ready(&mut app);
    let shown = sized(&mut app, 72, 20);
    let mut lines = shown.lines();
    assert_eq!(
        lines.next().unwrap(),
        format!("╭{}┬{}╮", "─".repeat(35), "─".repeat(34))
    );
    for row in lines.by_ref().take(16) {
        assert!(row.starts_with('│') && row.ends_with('│'));
        assert_eq!(row.chars().nth(36), Some('│'));
    }
    assert_eq!(
        lines.next().unwrap(),
        format!("╰{} 1/1 ─┴{}╯", "─".repeat(29), "─".repeat(34))
    );
    assert!(lines.next().unwrap().starts_with("READY"));
    assert!(lines.next().unwrap().starts_with("› s l"));
}

#[test]
fn trace_replays_batch_generators_after_sources_disappear() {
    let (dir, mut app) = app("p '{X}' '{sng}-{rng}-{rng}-{sha}',s u");
    fs::write(dir.path().join("Beta.txt"), "other").unwrap();
    app.refresh(true);
    ready(&mut app);
    let preview = app.preview.as_ref().unwrap();
    let (program, inputs) = preview.evidence.as_ref().unwrap();
    let source = app.files().get(1).unwrap();
    let destination = &preview
        .plan
        .as_ref()
        .unwrap()
        .changes
        .get(source)
        .unwrap()
        .destination;
    fs::remove_file(source).unwrap();
    let name = app
        .sources
        .as_ref()
        .unwrap()
        .kind(1)
        .unwrap()
        .name(source)
        .unwrap();
    let steps = inputs
        .inspect(program, dir.path(), 1, source, Some(name))
        .unwrap();
    assert!(steps.first().unwrap().path.starts_with("2-"));
    assert_eq!(dir.path().join(&steps.last().unwrap().path), *destination);
}

#[test]
fn trace_stops_at_the_failed_instruction_and_keeps_later_results_blank() {
    let (_dir, mut app) = app("i 0 '20230229 ',tss p,s u");
    ready(&mut app);
    press(&mut app, super::KeyCode::F(2));
    let shown = screen(&mut app);
    assert!(shown.contains("invalid calendar date"));
    assert!(shown.contains("20230229 Example.txt"));
    assert!(
        shown
            .lines()
            .any(|l| l.contains("tss p") && l.contains("ERROR"))
    );
    assert!(
        shown
            .lines()
            .any(|l| l.contains("s u") && !l.contains("Example") && !l.contains("ERROR"))
    );
    assert!(!shown.contains("not evaluated"));
}
#[test]
fn trace_survives_preflight_errors_but_not_syntax_errors() {
    let (dir, mut app) = app("s l,r 'example' 'other'");
    fs::write(dir.path().join("other.txt"), "occupied").unwrap();
    app.refresh(true);
    ready(&mut app);
    press(&mut app, super::KeyCode::F(2));
    assert!(app.diagnostic().is_some());
    assert!(
        screen(&mut app)
            .lines()
            .any(|l| l.contains("r 'example'") && l.contains("other.txt"))
    );
    app.edit(Event::Paste(",r".into()));
    ready(&mut app);
    assert!(!screen(&mut app).contains("Instruction"));
}

#[test]
fn diagnostics_edit_navigate_scroll_and_never_execute() {
    use super::KeyCode::{Down, Enter, F, Right, Up};
    let (dir, mut app) = app("s l");
    let long = format!("Z{}end.txt", "a".repeat(52));
    fs::write(dir.path().join(&long), "test").unwrap();
    app.refresh(true);
    ready(&mut app);
    press(&mut app, F(2));
    press(&mut app, Down);
    assert!(sized(&mut app, 72, 20).contains("Diagnostics · 2/2"));
    for _ in 0..20 {
        modified_arrow(&mut app, Right, super::KeyModifiers::SHIFT);
    }
    assert!(sized(&mut app, 72, 20).contains("end.txt"));
    press(&mut app, Up);
    app.input(Event::Paste(",em 'zip'".to_owned())).unwrap();
    assert!(screen(&mut app).contains("checking program"));
    ready(&mut app);
    assert!(screen(&mut app).contains("example.zip"));
    assert!(matches!(app.input(key(Enter)).unwrap(), Action::Stay));
    press(&mut app, F(2));
    assert!(app.dialog.is_none());
}

#[test]
fn trace_follows_the_caret_without_resubmitting_or_overriding_manual_scrolling() {
    use super::KeyCode::{F, Home, Left, PageDown};
    let (_dir, mut app) = app(&"s l,".repeat(24));
    ready(&mut app);
    let revision = app.revision;
    press(&mut app, F(2));
    assert!(sized(&mut app, 72, 20).contains("24  s l"));
    press(&mut app, Home);
    assert!(sized(&mut app, 72, 20).contains("Original"));
    press(&mut app, PageDown);
    assert!(!sized(&mut app, 72, 20).contains("Original"));
    app.input(Event::Key(super::KeyEvent::new(
        Left,
        super::KeyModifiers::CONTROL,
    )))
    .unwrap();
    assert_eq!(app.revision, revision);
}

#[test]
fn trace_reports_each_recorded_winner_even_if_the_folder_is_unchanged() {
    use crate::ocd::date::DateSource;
    let (_dir, mut app) = app("tss,tss,tss,tss,s l");
    ready(&mut app);
    let (_, inputs) = app.preview.as_mut().unwrap().evidence.as_mut().unwrap();
    *inputs = crate::ocd::mrn::interpreter::trace::Inputs::default();
    let day = chrono::NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
    for (i, source) in [DateSource::Exif, DateSource::Filesystem, DateSource::Path]
        .into_iter()
        .enumerate()
    {
        inputs.date(i, 0, Some((source, day)));
    }
    inputs.date(3, 0, None);
    press(&mut app, super::KeyCode::F(2));
    let shown = screen(&mut app);
    let notes: Vec<_> = shown
        .lines()
        .filter(|l| l.contains("tss") && l.contains("2024-02-29/"))
        .map(|l| l.split_once('(').unwrap().1.split_once(')').unwrap().0)
        .collect();
    assert_eq!(notes, ["EXIF", "filesystem", "path", "no date"]);
}

#[test]
fn trace_includes_corrections_date_folders_and_skips() {
    use super::KeyCode::{Enter, F};
    let (_dir, mut app) = app("tss p,d 0 9,p '{N}' 'track',s l");
    ready(&mut app);
    draft_filename(&mut app, "20240229 Trip.txt");
    press(&mut app, Enter);
    ready(&mut app);
    press(&mut app, F(2));
    let shown = screen(&mut app);
    for expected in [
        "Original",
        "Edited",
        "2024-02-29/20240229 Trip.txt (path)",
        "2024-02-29/Trip.txt (no match)",
        "2024-02-29/trip.txt",
    ] {
        assert!(shown.contains(expected), "{shown}");
    }
}
#[test]
fn trace_keeps_intermediate_empty_stems_and_original_operand_spelling() {
    let (_dir, mut app) = app("d 0 end,i 0 'x,y',r  ',' '_'");
    ready(&mut app);
    press(&mut app, super::KeyCode::F(2));
    let shown = screen(&mut app);
    assert!(
        shown
            .lines()
            .any(|l| l.contains("d 0 end") && l.contains("  .txt"))
    );
    assert!(
        shown
            .lines()
            .any(|l| l.contains("r  ',' '_'") && l.contains("x_y.txt"))
    );
}

fn modified_arrow(app: &mut App, code: super::KeyCode, mods: super::KeyModifiers) {
    app.input(Event::Key(super::KeyEvent::new(code, mods)))
        .unwrap();
}

#[test]
fn instruction_jumps_share_exact_spans_across_program_views() {
    use super::{
        KeyCode::{F, Home, Left, Right},
        KeyModifiers as Mods,
    };
    let (_dir, mut app) = app("s l,  r '界, x' '_',em 'jpg'");
    let revision = app.revision;
    press(&mut app, Home);
    modified_arrow(&mut app, Right, Mods::CONTROL);
    assert_eq!(app.editor.prefix(), "s l,  ");
    ready(&mut app);
    for panel in [None, Some(F(2)), Some(F(5))] {
        if let Some(key) = panel {
            press(&mut app, key);
        }
        press(&mut app, Home);
        for prefix in ["s l,  ", "s l,  r '界, x' '_',"] {
            modified_arrow(&mut app, Right, Mods::CONTROL);
            assert_eq!(app.editor.prefix(), prefix);
        }
        modified_arrow(&mut app, Left, Mods::CONTROL);
        assert_eq!(app.editor.prefix(), "s l,  ");
        modified_arrow(&mut app, Left, Mods::CONTROL);
        assert_eq!(app.editor.cursor, 0);
    }
    assert_eq!(app.revision, revision);
}

#[test]
fn invalid_program_jumps_by_word_without_using_old_spans() {
    use super::{
        KeyCode::{F, Left, Right},
        KeyModifiers as Mods,
    };
    let (_dir, mut app) = app("s l");
    ready(&mut app);
    press(&mut app, F(2));
    app.input(Event::Paste(",i 0 界字 next".into())).unwrap();
    ready(&mut app);
    modified_arrow(&mut app, Left, Mods::CONTROL);
    assert_eq!(app.editor.prefix(), "s l,i 0 界字 ");
    modified_arrow(&mut app, Left, Mods::CONTROL);
    assert_eq!(app.editor.prefix(), "s l,i 0 ");
    modified_arrow(&mut app, Right, Mods::CONTROL);
    assert_eq!(app.editor.prefix(), "s l,i 0 界字 ");
}

#[test]
fn plain_diagnostic_arrows_edit_by_character_not_result_offset() {
    use super::KeyCode::{F, Left, Right};
    let (_dir, mut app) = app("s l");
    ready(&mut app);
    press(&mut app, F(2));
    modified_arrow(&mut app, Right, super::KeyModifiers::SHIFT);
    assert_eq!(app.editor.cursor, 3);
    press(&mut app, Left);
    assert_eq!(app.editor.cursor, 2);
    assert_eq!(app.trace.offset, 1);
    modified_arrow(&mut app, Left, super::KeyModifiers::SHIFT);
    assert_eq!(app.trace.offset, 0);
    press(&mut app, Right);
    assert_eq!(app.editor.cursor, 3);
}

#[test]
fn selected_row_fills_both_panes_without_a_marker() {
    use ratatui::{Terminal, backend::TestBackend, style::Color};
    let (_dir, mut app) = app("s l");
    ready(&mut app);
    let mut term = Terminal::new(TestBackend::new(72, 20)).unwrap();
    term.draw(|f| app.render(f)).unwrap();
    let buffer = term.backend().buffer();
    for x in 1..71 {
        let cell = buffer.cell((x, 1)).unwrap();
        assert_ne!(cell.symbol(), "›");
        assert_eq!(cell.bg, if x == 36 { Color::Reset } else { Color::Black });
    }
    assert_eq!(buffer.cell((37, 1)).unwrap().symbol(), "●");
    assert_eq!(buffer.cell((39, 1)).unwrap().fg, Color::Green);
    assert_eq!(buffer.cell((35, 2)).unwrap().bg, Color::Reset);
}

#[test]
fn page_and_boundary_keys_use_the_visible_list_height() {
    use super::{
        KeyCode::{End, Home, PageDown, PageUp},
        KeyModifiers as M,
    };
    let (dir, mut app) = app("s l");
    for i in 0..40 {
        fs::write(dir.path().join(format!("{i}.txt")), "").unwrap();
    }
    app.refresh(true);
    ready(&mut app);
    sized(&mut app, 72, 20);
    press(&mut app, PageDown);
    assert!(sized(&mut app, 72, 20).contains(" 17/41 "));
    assert_eq!(app.first, 16);
    modified_arrow(&mut app, End, M::CONTROL);
    assert!(screen(&mut app).contains(" 41/41 "));
    press(&mut app, PageUp);
    assert_eq!(app.selected, 20);
    modified_arrow(&mut app, Home, M::CONTROL);
    assert_eq!(app.selected, 0);
    assert_eq!(app.editor.cursor, 3);
}
#[test]
fn changed_file_navigation_skips_unchanged_rows_including_in_f2() {
    use super::{
        KeyCode::{Down, F, Up},
        KeyModifiers as M,
    };
    let (dir, mut app) = app("s l");
    for name in ["middle.txt", "Zebra.txt"] {
        fs::write(dir.path().join(name), "").unwrap();
    }
    app.refresh(true);
    ready(&mut app);
    modified_arrow(&mut app, Down, M::SHIFT);
    assert_eq!(app.selected, 2);
    press(&mut app, F(2));
    modified_arrow(&mut app, Up, M::SHIFT);
    assert_eq!(app.selected, 0);
    modified_arrow(&mut app, Up, M::SHIFT);
    assert_eq!(app.selected, 0);
}

#[test]
fn inspected_source_survives_sort_and_rescan_but_not_removal() {
    let (dir, mut app) = app("s l");
    fs::write(dir.path().join("Zulu.txt"), "").unwrap();
    app.refresh(true);
    ready(&mut app);
    let mut next = app.config.clone();
    next.ordering.reverse = true;
    app.accept_options(next);
    ready(&mut app);
    assert_eq!(app.selected, 1);
    fs::write(dir.path().join("Middle.txt"), "").unwrap();
    app.refresh(true);
    ready(&mut app);
    assert_eq!(app.selected, 2);
    fs::remove_file(dir.path().join("Example.txt")).unwrap();
    app.refresh(true);
    ready(&mut app);
    assert_eq!(app.selected, 0);
}

#[test]
fn program_readline_shares_a_kill_buffer_across_views_not_filename_drafts() {
    use super::{
        KeyCode::{Char, F},
        KeyModifiers as M,
    };
    let (_dir, mut app) = app("s l,r s u");
    ready(&mut app);
    let revision = app.revision;
    let control = |app: &mut App, c| modified_arrow(app, Char(c), M::CONTROL);
    control(&mut app, 'a');
    modified_arrow(&mut app, Char('f'), M::ALT);
    assert_eq!(app.editor.prefix(), "s");
    assert_eq!(app.revision, revision);
    press(&mut app, F(2));
    control(&mut app, 'k');
    assert_eq!(app.editor.text, "s");
    ready(&mut app);
    press(&mut app, F(5));
    control(&mut app, 'y');
    assert_eq!(app.editor.text, "s l,r s u");
    ready(&mut app);
    press(&mut app, F(4));
    control(&mut app, 'u');
    press(&mut app, super::KeyCode::Esc);
    control(&mut app, 'y');
    assert_eq!(app.editor.text, "s l,r s u l,r s u");
}

#[test]
fn program_edits_whole_graphemes_and_keeps_combining_words_together() {
    use super::{
        KeyCode::{Backspace, Char, Delete, Left},
        KeyModifiers as M,
    };
    let (_dir, mut app) = app("cafe\u{301}👩‍💻");
    press(&mut app, Left);
    assert_eq!(app.editor.prefix(), "cafe\u{301}");
    press(&mut app, Delete);
    modified_arrow(&mut app, Char('b'), M::ALT);
    assert_eq!(app.editor.cursor, 0);
    modified_arrow(&mut app, Char('f'), M::ALT);
    press(&mut app, Backspace);
    assert_eq!(app.editor.text, "caf");
}

#[test]
fn cancel_keeps_staged_name_and_restore_removes_only_that_correction() {
    use super::{
        KeyCode::{Down, Enter, Esc, F, Tab},
        KeyModifiers,
    };
    let (dir, mut app) = app("s l");
    fs::write(dir.path().join("Zulu.txt"), "other").unwrap();
    app.refresh(true);
    ready(&mut app);
    draft_filename(&mut app, "First.txt");
    press(&mut app, Enter);
    ready(&mut app);
    press(&mut app, Down);
    draft_filename(&mut app, "Second.txt");
    press(&mut app, Enter);
    ready(&mut app);
    draft_filename(&mut app, "Discard.txt");
    press(&mut app, Esc);
    assert_eq!(app.pair(&dir.path().join("Zulu.txt")).1, "second.txt");
    press(&mut app, F(4));
    press(&mut app, Tab);
    filename_key(&mut app, 'r', KeyModifiers::CONTROL);
    press(&mut app, Enter);
    ready(&mut app);
    assert_eq!(app.pair(&dir.path().join("Zulu.txt")).1, "zulu.txt");
    assert_eq!(app.pair(&dir.path().join("Example.txt")).1, "first.txt");
}

fn exclude(app: &mut App) {
    modified_arrow(app, super::KeyCode::Char('x'), super::KeyModifiers::CONTROL);
    ready(app);
}
#[test]
fn exclusions_recompute_sequence_without_moving_draws_or_trace_indexes() {
    let (dir, mut app) = app("p '{X}' '{sng}-{rng}-{1}'");
    let last = dir.path().join("Zulu.txt");
    fs::write(&last, "").unwrap();
    app.refresh(true);
    ready(&mut app);
    let before = app.pair(&last).1;
    exclude(&mut app);
    assert_eq!(app.selected, 0);
    let after = app.pair(&last).1;
    assert_eq!(after, before.replacen("2-", "1-", 1));
    assert_eq!(app.reviewed_plan().unwrap().changes.len(), 1);
    press(&mut app, super::KeyCode::Down);
    press(&mut app, super::KeyCode::F(2));
    assert!(
        screen(&mut app)
            .lines()
            .any(|l| l.contains("{sng}") && l.contains(&after))
    );
    exclude(&mut app);
    assert!(app.reviewed_plan().unwrap().changes.is_empty());
    assert!(matches!(app.enter().unwrap(), Action::Stay));
    modified_arrow(
        &mut app,
        super::KeyCode::Char('l'),
        super::KeyModifiers::CONTROL,
    );
    ready(&mut app);
    assert_eq!(app.pair(&last).1, before);
}

#[test]
fn exclusions_follow_exact_sources_across_sort_filter_and_refresh_until_root_changes() {
    let (dir, mut app) = app("s l");
    let first = dir.path().join("Example.txt");
    let other = dir.path().join("Other.jpg");
    fs::write(&other, "").unwrap();
    app.refresh(true);
    ready(&mut app);
    let excluded = app.files().first().unwrap().clone();
    exclude(&mut app);
    let mut config = app.config.clone();
    config.ordering.reverse = true;
    app.accept_options(config.clone());
    ready(&mut app);
    assert!(!app.pair(&excluded).2);
    config.glob = Some(if excluded == first { "*.jpg" } else { "*.txt" }.to_owned());
    app.accept_options(config.clone());
    ready(&mut app);
    assert!(!app.files().contains(&excluded));
    config.glob = None;
    app.accept_options(config.clone());
    ready(&mut app);
    app.refresh(true);
    ready(&mut app);
    assert!(app.files().contains(&excluded));
    assert!(!app.pair(&excluded).2);
    let next = tempfile::tempdir().unwrap();
    config.traversal.dir = next.path().to_owned();
    app.accept_options(config);
    ready(&mut app);
    assert!(app.excluded.is_empty());
}

#[test]
fn exclusions_suspend_staged_corrections_and_reset_after_done() {
    let (dir, mut app) = app("");
    ready(&mut app);
    draft_filename(&mut app, "New.txt");
    press(&mut app, super::KeyCode::Enter);
    ready(&mut app);
    exclude(&mut app);
    assert!(app.reviewed_plan().unwrap().changes.is_empty());
    exclude(&mut app);
    assert_eq!(app.pair(&dir.path().join("Example.txt")).1, "New.txt");
    exclude(&mut app);
    app.completed = true;
    app.refresh(false);
    ready(&mut app);
    assert!(app.excluded.is_empty());
}

#[test]
fn listing_marks_changed_unchanged_and_excluded_without_hiding_rows() {
    let (dir, mut app) = app("s l");
    fs::write(dir.path().join("zulu.txt"), "").unwrap();
    app.refresh(true);
    ready(&mut app);
    let shown = screen(&mut app);
    assert!(shown.contains("│ 1 Example.txt"));
    assert!(shown.contains("│● example.txt"));
    assert!(shown.contains("│○ zulu.txt"));
    assert!(!shown.contains("╰─ ⊘"));
    exclude(&mut app);
    assert!(
        sized(&mut app, 72, 20)
            .lines()
            .any(|l| l.starts_with("╰─ ⊘ 1 ") && l.contains(" 1/2 ─┴"))
    );
    let shown = screen(&mut app);
    assert!(
        shown
            .lines()
            .any(|line| line.contains("│⊘ Example.txt")
                && line.matches("Example.txt").count() == 2)
    );
}

#[test]
fn excluded_rows_report_status_and_edits_stay_inactive_until_reincluded() {
    use super::KeyCode::{Enter, F};
    let (dir, mut app) = app("s l");
    ready(&mut app);
    press(&mut app, F(2));
    exclude(&mut app);
    let trace = screen(&mut app);
    assert!(trace.contains("Status      Excluded"));
    assert!(!trace.contains("Instruction"));
    press(&mut app, F(3));
    assert!(screen(&mut app).contains("Status      Excluded"));
    draft_filename(&mut app, "Later.txt");
    assert!(screen(&mut app).contains("Edit Filename · Excluded"));
    press(&mut app, Enter);
    ready(&mut app);
    assert!(app.reviewed_plan().unwrap().changes.is_empty());
    exclude(&mut app);
    assert_eq!(app.pair(&dir.path().join("Example.txt")).1, "later.txt");
}

#[test]
fn collision_markers_follow_the_current_plan_and_excluded_paths_stay_occupied() {
    use super::KeyCode::{Enter, F};
    let (dir, mut app) = app("");
    fs::write(dir.path().join("Occupied.txt"), "other").unwrap();
    app.refresh(true);
    ready(&mut app);
    draft_filename(&mut app, "Occupied.txt");
    press(&mut app, Enter);
    ready(&mut app);
    assert_eq!(screen(&mut app).matches('⊗').count(), 2);
    press(&mut app, F(3));
    assert!(screen(&mut app).contains("Proposed    Occupied.txt"));
    press(&mut app, F(2));
    assert!(screen(&mut app).contains("Conflict:"));
    press(&mut app, super::KeyCode::Down);
    exclude(&mut app);
    press(&mut app, F(2));
    let shown = screen(&mut app);
    assert!(shown.contains("│⊘ Occupied.txt"));
    assert!(shown.contains("│⊗ Example.txt"));
    assert!(matches!(app.enter().unwrap(), Action::Stay));
}

#[test]
fn conflict_keys_cycle_beyond_report_limit_and_exclusion_rechecks_the_plan() {
    use super::KeyCode::F;
    let (dir, mut app) = app("p '{X}' 'same'");
    for i in 0..20 {
        fs::write(dir.path().join(format!("{i}.txt")), "").unwrap();
    }
    app.refresh(true);
    ready(&mut app);
    let revision = app.revision;
    modified_arrow(&mut app, F(6), super::KeyModifiers::SHIFT);
    assert_eq!(app.selected, 20);
    press(&mut app, F(2));
    let detail = screen(&mut app);
    assert!(detail.contains("Example.txt"));
    assert!(detail.contains("would both become"));
    press(&mut app, F(6));
    assert_eq!(app.selected, 0);
    assert_eq!(app.revision, revision);
    assert_eq!(app.editor.text, "p '{X}' 'same'");
    exclude(&mut app);
    press(&mut app, F(6));
    assert_eq!(app.selected, 1);
}
#[test]
fn excluding_one_duplicate_releases_only_the_surviving_move() {
    let (dir, mut app) = app("p '{X}' 'same'");
    let last = dir.path().join("Zulu.txt");
    fs::write(&last, "").unwrap();
    app.refresh(true);
    ready(&mut app);
    assert!(matches!(app.enter().unwrap(), Action::Stay));
    exclude(&mut app);
    assert!(matches!(app.enter().unwrap(), Action::Apply));
    assert_eq!(app.reviewed_plan().unwrap().changes.len(), 1);
    assert!(app.reviewed_plan().unwrap().changes.contains_key(&last));
}

#[test]
fn excluded_descendant_blocks_an_implicit_directory_move() {
    let (dir, mut app) = app("s l");
    let parent = dir.path().join("Folder");
    fs::create_dir(&parent).unwrap();
    let child = parent.join("Child.txt");
    fs::write(&child, "").unwrap();
    app.config.mode = crate::ocd::options::Mode::All;
    app.config.traversal.recurse = true;
    app.refresh(true);
    ready(&mut app);
    app.selected = app.files().iter().position(|p| p == &child).unwrap();
    exclude(&mut app);
    assert!(
        app.conflict(&parent)
            .unwrap()
            .contains("would move excluded")
    );
    assert!(matches!(app.enter().unwrap(), Action::Stay));
    assert!(child.exists());
}

#[test]
fn excluded_dates_are_never_evaluated() {
    let (dir, mut app) = app("tss p");
    let bad = dir.path().join("20230229.txt");
    fs::write(&bad, "").unwrap();
    app.refresh(true);
    ready(&mut app);
    assert!(app.diagnostic().is_some());
    app.selected = app.files().iter().position(|p| p == &bad).unwrap();
    exclude(&mut app);
    assert!(app.diagnostic().is_none());
    assert!(!app.reviewed_plan().unwrap().changes.contains_key(&bad));
}
