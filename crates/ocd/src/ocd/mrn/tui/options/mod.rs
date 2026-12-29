//! A transactional draft. Editing a field never launches discovery or execution.
mod browser;
mod view;
use super::{Editor, Event, KeyCode, MassRenameArgs, ctrl};
use crate::ocd::{
    options::{Mode, Verbosity},
    ordering::SortBy,
    selection::parse_extension,
};
use anyhow::{Result, anyhow, bail};
use std::num::NonZeroUsize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Directory,
    Filter,
    Extensions,
    Selection,
    Traversal,
    Depth,
    Execution,
    Sort,
    Ordering,
    Output,
    Ok,
    Reset,
}

const ACCELERATORS: [(Field, char); 6] = [
    (Field::Selection, 's'),
    (Field::Traversal, 't'),
    (Field::Execution, 'e'),
    (Field::Sort, 'r'),
    (Field::Ordering, 'o'),
    (Field::Output, 'p'),
];

const TABS: [Field; 12] = [
    Field::Directory,
    Field::Filter,
    Field::Extensions,
    Field::Selection,
    Field::Traversal,
    Field::Depth,
    Field::Execution,
    Field::Sort,
    Field::Ordering,
    Field::Output,
    Field::Ok,
    Field::Reset,
];

const MODES: [Mode; 3] = [Mode::Files, Mode::Directories, Mode::All];
const SORTS: [SortBy; 6] = [
    SortBy::Extension,
    SortBy::Name,
    SortBy::Path,
    SortBy::Size,
    SortBy::Created,
    SortBy::Modified,
];
const LEVELS: [Verbosity; 5] = [
    Verbosity::Silent,
    Verbosity::Low,
    Verbosity::Medium,
    Verbosity::High,
    Verbosity::Debug,
];

#[derive(PartialEq, Eq, Clone, Copy)]
enum Traversal {
    Current,
    Recursive,
    Limited,
}
const DEPTHS: [Traversal; 3] = [Traversal::Current, Traversal::Recursive, Traversal::Limited];

pub(super) enum Outcome {
    Edit,
    Cancel,
    Accept(Box<MassRenameArgs>),
}

#[derive(Clone)]
pub(super) struct Panel {
    draft: MassRenameArgs,
    browser: Option<browser::Browser>,
    filter: Editor,
    extensions: Editor,
    depth: Editor,
    traversal: Traversal,
    focus: Field,
    check_row: usize,
    error: Option<String>,
    fits: bool,
}

impl Panel {
    pub(super) fn new(config: &MassRenameArgs) -> Self {
        let t = &config.traversal;
        let traversal = if t.recurse {
            Traversal::Recursive
        } else if t.max_depth.is_some() {
            Traversal::Limited
        } else {
            Traversal::Current
        };
        Self {
            draft: config.clone(),
            browser: None,
            filter: Editor::new(config.glob.clone().unwrap_or_default()),
            extensions: Editor::new(config.extensions.join(",")),
            traversal,
            depth: Editor::new(t.max_depth.map_or_else(|| "3".into(), |n| n.to_string())),
            focus: Field::Directory,
            check_row: 0,
            error: None,
            fits: true,
        }
    }

    // Preserve inactive entries across accepted edits without passing them
    // to discovery (e.g. extensions while selecting directories).
    pub(super) fn reopen(&self) -> Self {
        Self {
            focus: Field::Directory,
            check_row: 0,
            error: None,
            ..self.clone()
        }
    }

    fn enabled(&self, field: Field) -> bool {
        match field {
            Field::Extensions => self.draft.mode == Mode::Files,
            Field::Traversal => self.filter.text.is_empty(),
            Field::Depth => self.filter.text.is_empty() && self.traversal == Traversal::Limited,
            _ => true,
        }
    }

    fn tab(&mut self, back: bool) {
        let mut focus = self.focus;
        for _ in TABS {
            focus = cycle(&TABS, focus, back);
            if self.enabled(focus) {
                break;
            }
        }
        self.focus = focus;
        self.check_row = 0;
    }

    const fn editor(&mut self) -> Option<&mut Editor> {
        match self.focus {
            Field::Filter => Some(&mut self.filter),
            Field::Extensions => Some(&mut self.extensions),
            Field::Depth => Some(&mut self.depth),
            _ => None,
        }
    }

    pub(super) fn input(&mut self, ev: Event, launch: &MassRenameArgs) -> Outcome {
        if self.browser.is_some() {
            return self.browse(ev);
        }
        if let Event::Key(key) = ev {
            if key.code == KeyCode::Esc {
                return Outcome::Cancel;
            }
            if !self.fits {
                return Outcome::Edit;
            }
            self.error = None;
            match key.code {
                KeyCode::Char(c) if key.modifiers.contains(super::KeyModifiers::ALT) => {
                    self.accelerate(c);
                }
                KeyCode::Enter => return self.enter(),
                KeyCode::Char(' ') if self.focus == Field::Ok => return self.accept(),
                KeyCode::Char(' ') if self.focus == Field::Reset => {
                    *self = Self::new(launch);
                    self.focus = Field::Ok;
                }
                KeyCode::Tab | KeyCode::BackTab => self.tab(key.code == KeyCode::BackTab),
                _ => self.navigate(key),
            }
        } else if self.fits && matches!(ev, Event::Paste(_)) {
            self.edit(ev);
        }
        Outcome::Edit
    }

    fn enter(&mut self) -> Outcome {
        if self.focus != Field::Directory {
            return self.accept();
        }
        match browser::Browser::open(&self.draft.traversal.dir) {
            Ok(browser) => self.browser = Some(browser),
            Err(error) => self.error = Some(error.to_string()),
        }
        Outcome::Edit
    }

    fn browse(&mut self, event: Event) -> Outcome {
        let (Some(browser), Event::Key(key)) = (&mut self.browser, event) else {
            return Outcome::Edit;
        };
        if !self.fits && key.code != KeyCode::Esc {
            return Outcome::Edit;
        }
        match browser.input(key.code) {
            browser::Choice::Stay => {}
            browser::Choice::Cancel => self.browser = None,
            browser::Choice::Select(dir) => {
                self.draft.traversal.dir = dir;
                self.browser = None;
                return self.accept();
            }
        }
        Outcome::Edit
    }

    fn accelerate(&mut self, c: char) {
        let key = match c.to_ascii_lowercase() {
            'b' => 'r', // Also accept Alt+B for "sort by".
            other => other,
        };
        if let Some(&(field, _)) = ACCELERATORS
            .iter()
            .find(|&&(field, k)| k == key && self.enabled(field))
        {
            self.focus = field;
            self.check_row = 0;
        }
    }

    fn edit(&mut self, ev: Event) {
        let Some(editor) = self.editor() else { return };
        self.error = editor.edit(ev).err().map(|e| e.to_string());
    }

    fn navigate(&mut self, key: super::KeyEvent) {
        let code = key.code;
        if self.focus == Field::Depth && matches!(code, KeyCode::Up | KeyCode::Down) {
            self.focus = Field::Traversal;
            self.step(code == KeyCode::Up);
            return;
        }
        if let Some(editor) = self.editor() {
            if ctrl(key, 'u') {
                *editor = Editor::new(String::new());
            } else {
                self.edit(Event::Key(key));
            }
            return;
        }
        match code {
            KeyCode::Left | KeyCode::Right => self.horizontal(code == KeyCode::Left),
            KeyCode::Up | KeyCode::Down => self.step(code == KeyCode::Up),
            KeyCode::Char(' ') => self.toggle(),
            KeyCode::Char(c) if super::KeyModifiers::SHIFT.contains(key.modifiers) => {
                self.accelerate(c);
            }
            _ => {}
        }
    }

    fn horizontal(&mut self, back: bool) {
        let row: &[Field] = match self.focus {
            Field::Selection | Field::Traversal | Field::Execution => {
                &[Field::Selection, Field::Traversal, Field::Execution]
            }
            Field::Sort | Field::Ordering | Field::Output => {
                &[Field::Sort, Field::Ordering, Field::Output]
            }
            _ => &[Field::Ok, Field::Reset],
        };
        self.focus = cycle(row, self.focus, back);
        if !self.enabled(self.focus) {
            self.focus = cycle(row, self.focus, back);
        }
        self.check_row = 0;
    }

    fn step(&mut self, back: bool) {
        let c = &mut self.draft;
        match self.focus {
            Field::Selection => c.mode = cycle(&MODES, c.mode, back),
            Field::Traversal => {
                self.traversal = cycle(&DEPTHS, self.traversal, back);
                if self.traversal == Traversal::Limited {
                    self.focus = Field::Depth;
                }
            }
            Field::Sort => c.ordering.sort = cycle(&SORTS, c.ordering.sort, back),
            Field::Output => {
                let level = cycle(&LEVELS, c.output.verbosity(), back);
                c.output.silent = level == Verbosity::Silent;
                c.output.verbosity = match level {
                    Verbosity::Silent | Verbosity::Low => 0,
                    Verbosity::Medium => 1,
                    Verbosity::High => 2,
                    Verbosity::Debug => 3,
                };
            }
            Field::Execution => self.check_row = cycle(&[0, 1, 2], self.check_row, back),
            Field::Ordering => self.check_row = cycle(&[0, 1, 2, 3], self.check_row, back),
            _ => self.tab(back),
        }
    }

    const fn toggle(&mut self) {
        let c = &mut self.draft;
        let flag = match (self.focus, self.check_row) {
            (Field::Execution, 0) => &mut c.execution.dry_run,
            (Field::Execution, 1) => &mut c.execution.git,
            (Field::Execution, 2) => &mut c.execution.undo,
            (Field::Ordering, 0) => &mut c.ordering.reverse,
            (Field::Ordering, 1) => &mut c.ordering.mix_dirs,
            (Field::Ordering, 2) => &mut c.ordering.lexical,
            (Field::Ordering, 3) => &mut c.ordering.case_sensitive,
            _ => return,
        };
        *flag = !*flag;
    }

    fn accept(&mut self) -> Outcome {
        match self.validate() {
            Ok(c) => Outcome::Accept(Box::new(c)),
            Err(e) => {
                self.error = Some(e.to_string());
                Outcome::Edit
            }
        }
    }

    fn validate(&mut self) -> Result<MassRenameArgs> {
        let mut c = self.draft.clone();
        self.focus = Field::Directory;
        if !c.traversal.dir.is_dir() {
            bail!("Directory does not exist or is not a directory");
        }
        self.focus = Field::Filter;
        c.glob = (!self.filter.text.is_empty()).then(|| self.filter.text.clone());
        if let Some(pattern) = &c.glob {
            glob::Pattern::new(pattern)?;
        }
        self.focus = Field::Extensions;
        c.extensions = if self.enabled(Field::Extensions) && !self.extensions.text.is_empty() {
            self.extensions
                .text
                .split(',')
                .map(|s| parse_extension(s.trim()).map_err(anyhow::Error::msg))
                .collect::<Result<_>>()?
        } else {
            Vec::new()
        };
        self.focus = Field::Depth;
        // A glob supersedes recursion, just as it does in the CLI.
        c.traversal.recurse = self.traversal == Traversal::Recursive;
        c.traversal.max_depth = if self.enabled(Field::Depth) {
            Some(
                self.depth
                    .text
                    .parse::<NonZeroUsize>()
                    .map_err(|_| anyhow!("Depth must be a positive integer"))?,
            )
        } else {
            None
        };
        Ok(c)
    }
}

fn cycle<T: Copy + PartialEq>(values: &[T], current: T, back: bool) -> T {
    let mut pairs = values.iter().zip(values.iter().cycle().skip(1));
    pairs
        .find_map(|(&a, &b)| {
            let (from, to) = if back { (b, a) } else { (a, b) };
            (from == current).then_some(to)
        })
        .unwrap_or(current)
}

#[cfg(test)]
mod tests {
    use super::super::{Event, KeyCode, KeyEvent, KeyModifiers};
    use super::{Field, Outcome, Panel};
    use crate::ocd::mrn::args::MassRenameArgs;
    use clap::Parser;
    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        args: MassRenameArgs,
    }

    #[test]
    fn alt_focuses_only_enabled_groups_without_editing() {
        let config = Cli::parse_from(["mrn", "s l", "*.jpg"]).args;
        let mut panel = Panel::new(&config);
        for (key, expected) in [
            ('S', Field::Selection),
            ('t', Field::Selection),
            ('e', Field::Execution),
            ('r', Field::Sort),
            ('o', Field::Ordering),
            ('p', Field::Output),
            ('b', Field::Sort),
        ] {
            let ev = Event::Key(KeyEvent::new(KeyCode::Char(key), KeyModifiers::ALT));
            assert!(matches!(panel.input(ev, &config), Outcome::Edit));
            assert_eq!(panel.focus, expected);
        }
        panel.filter = super::Editor::new(String::new());
        panel.accelerate('t');
        assert_eq!(panel.focus, Field::Traversal);
        assert_eq!(panel.draft.ordering, config.ordering);
        assert_eq!(panel.draft.traversal.dir, config.traversal.dir);
    }
}
