//! Shell-style recall only: never load historical paths, options or edits.
use super::{App, Editor, Output, history};

#[derive(Default)]
pub(super) struct Recall {
    programs: Vec<String>,
    draft: Option<Editor>,
    depth: usize,
}
impl Recall {
    pub fn load(settings: &history::Settings) -> Self {
        let programs = settings.programs().unwrap_or_else(|e| {
            Output::warning(&e.context("could not load MRN history"));
            Vec::new()
        });
        Self {
            programs,
            ..Self::default()
        }
    }
    pub fn accepted(&mut self, text: &str) {
        if !text.is_empty() {
            self.programs.push(text.to_owned());
        }
        self.draft = None;
        self.depth = 0;
    }

    fn step(&mut self, editor: &mut Editor, older: bool) -> bool {
        let depth = if older {
            self.depth.saturating_add(1).min(self.programs.len())
        } else {
            self.depth.saturating_sub(1)
        };
        if depth == self.depth {
            return false;
        }
        if self.depth == 0 {
            self.draft = Some(editor.clone());
        }
        self.depth = depth;
        if let Some(program) = self.programs.get(self.programs.len().saturating_sub(depth)) {
            *editor = Editor::new(program.clone());
        } else if let Some(draft) = self.draft.take() {
            *editor = draft;
        }
        true
    }
}
impl App {
    pub(super) fn recall(&mut self, older: bool) {
        if self.recall.step(&mut self.editor, older) {
            self.refresh(false);
        }
    }
}
