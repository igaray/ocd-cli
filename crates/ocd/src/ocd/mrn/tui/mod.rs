//! MRN editor. The worker computes previews but never executes them.
mod diagnostic;
mod editor;
mod filename;
mod help;
mod layout;
mod options;
mod preview;
mod readline;
#[cfg(test)]
mod tests;
mod trace;
mod view;
use super::{MassRenameArgs, Output};
use crate::ocd::execution;
use crate::ocd::plan::Plan;
use anyhow::{Context, Result, bail};
use crossterm::{
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute,
};
use editor::Editor;
use preview::{Preview, Problem, Request, Worker};
use std::{
    io::{self, IsTerminal},
    sync::mpsc::TryRecvError,
    time::{Duration, Instant},
};

struct Restore;
impl Drop for Restore {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), event::DisableBracketedPaste);
        ratatui::restore();
    }
}

pub(super) fn run(config: &MassRenameArgs) -> Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        bail!("MRN requires a terminal; use ocd mrn --noui 's l' for batch processing");
    }
    let mut app = App::new(config);
    loop {
        let outcome = {
            let _restore = Restore;
            let mut terminal = ratatui::try_init()?;
            execute!(io::stdout(), event::EnableBracketedPaste)?;
            session(&mut app, &mut terminal)?
        };
        let Some(outcome) = outcome else {
            return Ok(());
        };
        let output = Output::new(app.config.output.verbosity());
        output.plan(app.reviewed_plan()?);
        let Some(result) = outcome.execution else {
            return Ok(());
        };
        result.report(&output)?;
        // Keep the completed comparison for inspection only. A subsequent
        // evaluation must rediscover the files, not reuse pre-rename stamps.
        app.completed = true;
    }
}

struct Review {
    execution: Option<execution::Outcome>,
}

fn session(app: &mut App, terminal: &mut ratatui::DefaultTerminal) -> Result<Option<Review>> {
    let mut dirty = true;
    loop {
        if app.preview.is_none() && !event::poll(Duration::ZERO)? {
            dirty |= app.receive()?;
        }
        if dirty {
            terminal.draw(|frame| app.render(frame))?;
            dirty = false;
        }
        if !event::poll(Duration::from_millis(30))? {
            continue;
        }
        let ev = event::read()?;
        // Never turn an Enter typed while pending into approval after redraw.
        if let Event::Key(key) = ev {
            if key.kind == KeyEventKind::Release {
                continue;
            }
            if key.code == KeyCode::Enter && key.kind != KeyEventKind::Press {
                continue;
            }
        }
        match app.input(ev)? {
            Action::Quit => return Ok(None),
            Action::Apply => return app.apply(terminal).map(Some),
            Action::Stay => dirty = true,
        }
    }
}

enum Action {
    Stay,
    Quit,
    Apply,
}
enum Draft {
    Options,
    Filename,
}

#[derive(Clone, Copy)]
enum Dialog {
    Details,
    Diagnostic,
}

struct App {
    launch: MassRenameArgs,
    names: filename::Names,
    filename: Option<filename::Filename>,
    help: Option<help::Help>,
    panel: Option<options::Panel>,
    foreground: Draft,
    saved_panel: Option<options::Panel>,
    recheck: bool,
    config: MassRenameArgs,
    editor: Editor,
    killed: String,
    worker: Worker,
    revision: u64,
    scan: u64,
    selected: usize,
    anchor: Option<std::path::PathBuf>,
    page: usize,
    first: usize,
    sources: Option<std::sync::Arc<preview::Snapshot>>,
    // Display only. Enter can only use the current revision's checked preview.
    last_good: Option<Plan>,
    preview: Option<Preview>,
    message: Option<Problem>,
    dialog: Option<Dialog>,
    dialog_offset: usize,
    trace: trace::Table,
    visible: bool,
    completed: bool,
}

impl App {
    fn new(c: &MassRenameArgs) -> Self {
        let mut app = Self {
            launch: c.clone(),
            names: filename::Names::default(),
            filename: None,
            help: None,
            panel: None,
            foreground: Draft::Options,
            saved_panel: None,
            recheck: false,
            config: c.clone(),
            editor: Editor::new(c.input.clone().unwrap_or_default()),
            worker: Worker::start(),
            revision: 0,
            scan: 0,
            killed: String::new(),
            selected: 0,
            anchor: None,
            page: 1,
            first: 0,
            sources: None,
            last_good: None,
            preview: None,
            message: None,
            dialog: None,
            dialog_offset: 0,
            trace: trace::Table::default(),
            visible: false,
            completed: false,
        };
        app.refresh(true);
        app
    }

    fn refresh(&mut self, rescan: bool) {
        let rescan = rescan || self.completed;
        self.dialog_offset = 0;
        self.trace = trace::Table::default();
        self.completed = false;
        if let Some(previous) = self.preview.take().filter(|p| p.error.is_none()) {
            self.last_good = previous.plan;
        }
        self.recheck = false;
        self.message = None;
        self.revision = self.revision.wrapping_add(1);
        if rescan {
            self.filename = None;
            self.names = filename::Names::default();
            self.last_good = None;
            if self.sources.is_some() {
                self.anchor = self.files().get(self.selected).cloned();
            }
            self.sources = None;
            self.selected = 0;
            self.scan = self.revision;
        }
        let job = Request {
            names: self.names.clone(),
            config: self.config.clone(),
            text: self.editor.text.clone(),
            revision: self.revision,
            scope: self.scan,
        };
        let _ = self.worker.requests.send(job);
    }

    fn receive(&mut self) -> Result<bool> {
        let result = loop {
            match self.worker.results.try_recv() {
                Ok((revision, result)) if revision == self.revision => break result,
                Err(TryRecvError::Disconnected) => bail!("preview worker stopped"),
                Ok(_) => {}
                Err(TryRecvError::Empty) => return Ok(false),
            }
        };
        if result.error.is_none() {
            self.last_good = None;
        }
        self.restore_selection(result.snapshot.as_ref());
        self.sources.clone_from(&result.snapshot);
        self.preview = Some(result);
        if self.recheck {
            self.recheck_execution();
        }
        Ok(true)
    }

    fn restore_selection(&mut self, next: Option<&std::sync::Arc<preview::Snapshot>>) {
        let Some(snapshot) = next else {
            self.selected = 0;
            return;
        };
        if self
            .sources
            .as_ref()
            .is_some_and(|old| std::sync::Arc::ptr_eq(old, snapshot))
        {
            return;
        }
        let saved = self.anchor.take();
        let source = saved.as_ref().or_else(|| self.files().get(self.selected));
        self.selected = source
            .and_then(|path| snapshot.files.iter().position(|p| p == path))
            .unwrap_or_default();
    }

    fn diagnostic(&self) -> Option<&Problem> {
        self.message
            .as_ref()
            .or_else(|| self.preview.as_ref()?.error.as_ref())
    }

    fn accept_options(&mut self, next: MassRenameArgs) {
        let old = std::mem::replace(&mut self.config, next);
        let c = &self.config;
        if old.traversal != c.traversal
            || old.mode != c.mode
            || old.glob != c.glob
            || old.extensions != c.extensions
        {
            let new_root = old.traversal.dir != c.traversal.dir;
            self.refresh(true);
            if new_root {
                self.anchor = None;
            }
        } else if old.ordering != c.ordering {
            self.refresh(false);
        } else if !self.completed
            && (old.execution.git, old.execution.undo, old.execution.dry_run)
                != (c.execution.git, c.execution.undo, c.execution.dry_run)
        {
            self.recheck_execution();
        }
    }

    // Execution-only edits must never rerun the interpreter. An in-flight
    // result still carries the old policy, so recheck it on arrival.
    fn recheck_execution(&mut self) {
        self.recheck = self.preview.is_none();
        let Some(p) = &mut self.preview else { return };
        let Some(plan) = p.plan.take() else { return };
        let plan = plan.with_git(self.config.execution.git);
        let check = p
            .snapshot
            .as_ref()
            .context("missing source snapshot")
            .and_then(|s| s.check())
            .and_then(|()| preview::check(&plan, &self.config));
        p.error = check.err().map(|e| Problem::Message(format!("{e:#}")));
        if p.error.is_none() {
            self.last_good = None;
        }
        p.plan = Some(plan);
    }

    // Read-only views replace each other. Both editors can retain drafts,
    // but only the foreground editor receives keys or draws a cursor.
    const fn filename_active(&self) -> bool {
        self.filename.is_some()
            && (self.panel.is_none() || matches!(self.foreground, Draft::Filename))
    }

    fn switch_panel(&mut self, number: u8) {
        self.dialog_offset = 0;
        match number {
            5 => {
                self.help = if self.help.is_some() {
                    None
                } else {
                    Some(help::Help::default())
                };
                self.dialog = None;
                return;
            }
            2 => {
                self.dialog = (!matches!(self.dialog, Some(Dialog::Diagnostic)))
                    .then_some(Dialog::Diagnostic);
            }
            3 if self.files().get(self.selected).is_some() => self.dialog = Some(Dialog::Details),
            1 => {
                self.panel.get_or_insert_with(|| {
                    self.saved_panel
                        .as_ref()
                        .map_or_else(|| options::Panel::new(&self.config), options::Panel::reopen)
                });
                self.foreground = Draft::Options;
                self.dialog = None;
            }
            4 => {
                if self.filename.is_none() {
                    self.open_filename();
                }
                if self.filename.is_none() {
                    return;
                }
                self.foreground = Draft::Filename;
                self.dialog = None;
            }
            _ => return,
        }
        self.help = None;
    }

    fn input(&mut self, event: Event) -> Result<Action> {
        if matches!(event, Event::Key(key) if ctrl(key, 'c')) {
            return Ok(Action::Quit);
        }
        if !self.visible {
            return Ok(
                if matches!(event, Event::Key(key) if key.code == KeyCode::Esc) {
                    Action::Quit
                } else {
                    Action::Stay
                },
            );
        }
        if matches!(event, Event::Key(key) if key.code == KeyCode::Esc) {
            return Ok(self.escape());
        }
        if let Event::Key(key) = event
            && let KeyCode::F(number @ 1..=5) = key.code
        {
            self.switch_panel(number);
            return Ok(Action::Stay);
        }
        self.panel_input(event)
    }

    fn escape(&mut self) -> Action {
        if self.help.is_none()
            && self.dialog.is_none()
            && self.panel.is_none()
            && self.filename.is_none()
        {
            return Action::Quit;
        }
        self.help = None;
        self.dialog = None;
        self.panel = None;
        self.filename = None;
        Action::Stay
    }

    fn panel_input(&mut self, event: Event) -> Result<Action> {
        if let Some(help) = &mut self.help {
            match event {
                Event::Key(key) if key.code == KeyCode::Enter || help.scroll(key) => {}
                _ => self.edit(event),
            }
            return Ok(Action::Stay);
        }
        if matches!(self.dialog, Some(Dialog::Diagnostic)) {
            return self.trace_input(event);
        }
        if self.dialog.is_some() {
            if let Event::Key(key) = event {
                match key.code {
                    KeyCode::Down => self.dialog_offset = self.dialog_offset.saturating_add(1),
                    KeyCode::Up => self.dialog_offset = self.dialog_offset.saturating_sub(1),
                    _ => self.dialog = None,
                }
            }
            return Ok(Action::Stay);
        }
        if self.filename_active() {
            self.filename_input(event);
            return Ok(Action::Stay);
        }
        if let Some(panel) = &mut self.panel {
            match panel.input(event, &self.launch) {
                options::Outcome::Edit => {}
                options::Outcome::Accept(next) => {
                    self.saved_panel = self.panel.take();
                    self.accept_options(*next);
                }
            }
            return Ok(Action::Stay);
        }
        self.main_input(event)
    }

    fn navigate(&mut self, key: KeyEvent) {
        let last = self.files().len().saturating_sub(1);
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        self.selected = match key.code {
            KeyCode::Up | KeyCode::Down if shift => self
                .next_change(key.code == KeyCode::Down)
                .unwrap_or(self.selected),
            KeyCode::Up => self.selected.saturating_sub(1),
            KeyCode::Down => self.selected.saturating_add(1).min(last),
            KeyCode::PageUp => {
                self.first = self.first.saturating_sub(self.page);
                self.selected.saturating_sub(self.page)
            }
            KeyCode::PageDown => {
                self.first = self.first.saturating_add(self.page);
                self.selected.saturating_add(self.page).min(last)
            }
            KeyCode::Home => 0,
            KeyCode::End => last,
            _ => self.selected,
        };
    }

    fn next_change(&self, forward: bool) -> Option<usize> {
        let plan = self.display_plan()?;
        let changed = |i: &usize| {
            self.files()
                .get(*i)
                .is_some_and(|p| plan.changes.contains_key(p))
        };
        if forward {
            (self.selected.saturating_add(1)..self.files().len()).find(changed)
        } else {
            (0..self.selected).rev().find(changed)
        }
    }

    fn main_input(&mut self, event: Event) -> Result<Action> {
        if let Event::Key(k) = event {
            match k.code {
                KeyCode::Enter => return self.enter(),
                KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown => {
                    self.navigate(k);
                }
                KeyCode::Home | KeyCode::End if k.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.navigate(k);
                }
                _ if ctrl(k, 'r') => self.refresh(true),
                _ => self.edit(event),
            }
        } else if matches!(event, Event::Paste(_)) {
            self.edit(event);
        }
        Ok(Action::Stay)
    }

    fn edit(&mut self, event: Event) {
        if let Event::Key(key) = event
            && key.modifiers == KeyModifiers::CONTROL
            && matches!(key.code, KeyCode::Left | KeyCode::Right)
        {
            let current = self
                .preview
                .as_ref()
                .and_then(|p| p.evidence.as_ref())
                .map(|(program, _)| program);
            // The worker may still be checking the edit. Never use stale spans.
            let parsed;
            let program = if current.is_some() {
                current
            } else {
                parsed = super::parse_program(&self.editor.text).ok();
                parsed.as_ref()
            };
            self.editor.jump(key.code == KeyCode::Right, program);
            return;
        }
        let mut input = readline::Readline {
            editor: &mut self.editor,
            killed: &mut self.killed,
        };
        match input.edit(event) {
            Ok(true) => self.refresh(false),
            Err(e) => self.message = Some(Problem::Message(e.to_string())),
            Ok(false) => {}
        }
    }

    fn reviewed_plan(&self) -> Result<&Plan> {
        self.preview
            .as_ref()
            .and_then(|p| p.plan.as_ref())
            .context("missing reviewed plan")
    }

    // The event loop is finished. No further input can edit or resubmit the plan.
    fn apply(&self, terminal: &mut ratatui::DefaultTerminal) -> Result<Review> {
        let plan = self.reviewed_plan()?;
        if self.config.execution.dry_run {
            return Ok(Review { execution: None });
        }
        let total = plan.changes.len();
        let mut last = Instant::now();
        let execution = execution::execute_checked(plan, self.config.execution.undo, |done| {
            if done == 0 || done == total || last.elapsed() >= Duration::from_millis(33) {
                terminal.draw(|frame| self.render_progress(frame, done, total))?;
                last = Instant::now();
            }
            Ok(())
        });
        Ok(Review {
            execution: Some(execution),
        })
    }

    fn enter(&mut self) -> Result<Action> {
        if self.completed || !self.visible || self.message.is_some() {
            return Ok(Action::Stay);
        }
        let Some(p) = &mut self.preview else {
            return Ok(Action::Stay);
        };
        if p.error.is_some() {
            return Ok(Action::Stay);
        }
        let Some(plan) = p.plan.as_ref().filter(|p| !p.changes.is_empty()) else {
            return Ok(Action::Stay);
        };
        let snapshot = p.snapshot.as_ref().context("missing source snapshot")?;
        if let Err(e) = snapshot
            .check()
            .and_then(|()| preview::check(plan, &self.config))
        {
            p.error = Some(Problem::Message(format!("{e:#} · Ctrl-R refresh")));
            return Ok(Action::Stay);
        }
        Ok(Action::Apply)
    }
}

fn ctrl(key: KeyEvent, c: char) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char(c)
}
