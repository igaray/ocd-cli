//! MRN editor. The worker computes previews but never executes them.
mod diagnostic;
mod editor;
mod preview;
#[cfg(test)]
mod tests;
mod view;
use super::{Execution, MassRenameArgs, Output, Speaker, carry_out};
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
    time::Duration,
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
    let Some(plan) = session(config)? else {
        return Ok(());
    };
    carry_out(
        &plan,
        &Output::new(config.verbosity()),
        Execution {
            dry_run: config.dry_run,
            undo: config.undo,
            yes: true,
        },
    )
}

fn session(config: &MassRenameArgs) -> Result<Option<Plan>> {
    let _restore = Restore;
    let mut terminal = ratatui::try_init()?;
    execute!(io::stdout(), event::EnableBracketedPaste)?;
    let mut app = App::new(config);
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
            Action::Apply => return Ok(app.preview.and_then(|p| p.plan)),
            Action::Stay => dirty = true,
        }
    }
}

enum Action {
    Stay,
    Quit,
    Apply,
}
enum Dialog {
    Paths,
    Error,
}

struct App {
    config: MassRenameArgs,
    editor: Editor,
    worker: Worker,
    revision: u64,
    scan: u64,
    selected: usize,
    sources: Option<std::sync::Arc<preview::Snapshot>>,
    // Display only. Enter can only use the current revision's checked preview.
    last_good: Option<Plan>,
    preview: Option<Preview>,
    message: Option<Problem>,
    dialog: Option<Dialog>,
    visible: bool,
}

impl App {
    fn new(c: &MassRenameArgs) -> Self {
        let mut app = Self {
            config: c.clone(),
            editor: Editor::new(c.input.clone().unwrap_or_default()),
            worker: Worker::start(),
            revision: 0,
            scan: 0,
            selected: 0,
            sources: None,
            last_good: None,
            preview: None,
            message: None,
            dialog: None,
            visible: false,
        };
        app.refresh(true);
        app
    }

    fn refresh(&mut self, rescan: bool) {
        if let Some(previous) = self.preview.take().filter(|p| p.error.is_none()) {
            self.last_good = previous.plan;
        }
        self.message = None;
        self.revision = self.revision.wrapping_add(1);
        if rescan {
            self.last_good = None;
            self.sources = None;
            self.selected = 0;
            self.scan = self.revision;
        }
        let job = Request {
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
        self.sources.clone_from(&result.snapshot);
        self.preview = Some(result);
        Ok(true)
    }

    fn diagnostic(&self) -> Option<&Problem> {
        self.message
            .as_ref()
            .or_else(|| self.preview.as_ref()?.error.as_ref())
    }

    fn input(&mut self, event: Event) -> Result<Action> {
        if self.dialog.is_some() && matches!(event, Event::Paste(_)) {
            return Ok(Action::Stay);
        }
        if let Event::Key(k) = event {
            if ctrl(k, 'c') {
                return Ok(Action::Quit);
            }
            if k.code == KeyCode::F(1) && self.diagnostic().is_some() {
                self.dialog = Some(Dialog::Error);
            }
            if k.code == KeyCode::F(1) {
                return Ok(Action::Stay);
            }
            if self.dialog.take().is_some() {
                return Ok(Action::Stay);
            }
            match k.code {
                KeyCode::Enter => return self.enter(),
                KeyCode::Up => self.selected = self.selected.saturating_sub(1),
                KeyCode::Down => {
                    self.selected = self
                        .selected
                        .saturating_add(1)
                        .min(self.files().len().saturating_sub(1));
                }
                KeyCode::Esc => return Ok(Action::Quit),
                KeyCode::F(2) => self.dialog = Some(Dialog::Paths),
                _ if ctrl(k, 'r') => self.refresh(true),
                _ => self.edit(event),
            }
        } else if matches!(event, Event::Paste(_)) {
            self.edit(event);
        }
        Ok(Action::Stay)
    }

    fn edit(&mut self, event: Event) {
        match self.editor.edit(event) {
            Ok(true) => self.refresh(false),
            Err(e) => self.message = Some(Problem::Message(e.to_string())),
            Ok(false) => {}
        }
    }

    fn enter(&mut self) -> Result<Action> {
        if !self.visible || self.message.is_some() {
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
