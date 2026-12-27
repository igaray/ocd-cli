use super::{Event, KeyCode, KeyModifiers, MassRenameArgs};
use crate::ocd::options::Mode;
use anyhow::{Result, bail};
use clap::ValueEnum;

pub(super) struct Editor {
    pub text: String,
    pub cursor: usize,
}
impl Editor {
    pub const fn new(text: String) -> Self {
        Self {
            cursor: text.len(),
            text,
        }
    }
    pub fn prefix(&self) -> &str {
        self.text.get(..self.cursor).unwrap_or_default()
    }
    fn left(&self) -> usize {
        self.prefix()
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }
    fn right(&self) -> usize {
        self.text
            .get(self.cursor..)
            .and_then(|s| s.chars().next())
            .map_or(self.cursor, |c| self.cursor.saturating_add(c.len_utf8()))
    }
    pub fn edit(&mut self, event: Event) -> Result<bool> {
        let insert = match event {
            Event::Paste(text) => text,
            Event::Key(k) => match k.code {
                KeyCode::Char(c)
                    if !k
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    c.to_string()
                }
                KeyCode::Backspace if self.cursor > 0 => {
                    self.cursor = self.left();
                    self.text.remove(self.cursor);
                    return Ok(true);
                }
                KeyCode::Delete if self.cursor < self.text.len() => {
                    self.text.remove(self.cursor);
                    return Ok(true);
                }
                code => {
                    self.cursor = match code {
                        KeyCode::Left => self.left(),
                        KeyCode::Right => self.right(),
                        KeyCode::Home => 0,
                        KeyCode::End => self.text.len(),
                        _ => self.cursor,
                    };
                    return Ok(false);
                }
            },
            _ => return Ok(false),
        };
        if insert.chars().any(char::is_control) {
            bail!("Paste one line only; edit to resume");
        }
        self.text.insert_str(self.cursor, &insert);
        self.cursor = self.cursor.saturating_add(insert.len());
        Ok(true)
    }
}

pub(super) struct Scope {
    fields: [(&'static str, Editor); 4],
    current: usize,
}
impl Scope {
    pub fn new(c: &MassRenameArgs) -> Self {
        Self {
            fields: [
                ("Glob", Editor::new(c.glob.clone().unwrap_or_default())),
                ("Root", Editor::new(c.traversal.dir.display().to_string())),
                (
                    "Mode: files/directories/all",
                    Editor::new(format!("{:?}", c.mode).to_lowercase()),
                ),
                (
                    "Recurse: yes/no",
                    Editor::new(if c.traversal.recurse { "yes" } else { "no" }.into()),
                ),
            ],
            current: 0,
        }
    }
    pub fn field(&self) -> Option<&(&'static str, Editor)> {
        self.fields.get(self.current)
    }
    pub fn handle(&mut self, event: Event, c: &mut MassRenameArgs) -> Result<bool> {
        if let Event::Key(k) = event {
            match k.code {
                KeyCode::Tab | KeyCode::Down => {
                    self.current = self.current.saturating_add(1) % 4;
                    return Ok(false);
                }
                KeyCode::BackTab | KeyCode::Up => {
                    self.current = self.current.saturating_add(3) % 4;
                    return Ok(false);
                }
                KeyCode::Enter => {
                    self.accept(c)?;
                    return Ok(true);
                }
                _ => {}
            }
        }
        if let Some((_, editor)) = self.fields.get_mut(self.current) {
            editor.edit(event)?;
        }
        Ok(false)
    }
    fn accept(&self, c: &mut MassRenameArgs) -> Result<()> {
        let [(_, glob), (_, root), (_, mode), (_, rec)] = &self.fields;
        let mode = Mode::from_str(&mode.text, true).map_err(anyhow::Error::msg)?;
        let recurse = match rec.text.as_str() {
            "yes" => true,
            "no" => false,
            _ => bail!("Use yes or no"),
        };
        if root.text.is_empty() {
            bail!("Root cannot be empty");
        }
        if c.traversal.max_depth.is_some() && (recurse || !glob.text.is_empty()) {
            bail!("--max-depth conflicts with glob or recursion");
        }
        if mode != Mode::Files && !c.extensions.is_empty() {
            bail!("--extensions requires files mode");
        }
        c.mode = mode;
        c.glob = (!glob.text.is_empty()).then(|| glob.text.clone());
        c.traversal.dir = (&root.text).into();
        c.traversal.recurse = recurse;
        Ok(())
    }
}
