//! Default bindings. Global shortcuts take priority, then the active panel,
//! then shared editing. Paste is text, never a shortcut.
use super::{Event, KeyCode, KeyEvent, KeyModifiers, options::Field};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Scope {
    Global,
    Listing,
    History,
    Program,
    Help,
    Diagnostics,
    Details,
    Options,
    OptionText,
    Mnemonic,
    Browser,
    Filename,
    Tokens,
    Readline,
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command {
    Unbound,
    Quit,
    Escape,
    Options,
    Diagnostics,
    Details,
    Filename,
    Help,
    Apply,
    Refresh,
    Older,
    Newer,
    ToggleExclusion,
    IncludeAll,
    Previous,
    Next,
    PreviousChange,
    NextChange,
    NextConflict,
    PreviousConflict,
    PageBack,
    PageForward,
    First,
    Last,
    PreviousInstruction,
    NextInstruction,
    ScrollLeft,
    ScrollRight,
    Accept,
    Activate,
    FocusNext,
    FocusPrevious,
    Restore,
    Clear,
    Group(Field),
    LeftGroup,
    RightGroup,
    SelectDirectory,
    OpenDirectory,
    Descend,
    Parent,
    PreviousToken,
    NextToken,
    MoveLeft,
    MoveRight,
    MoveFirst,
    MoveLast,
    Insert(char),
    Backspace,
    Delete,
    CharLeft,
    CharRight,
    Start,
    End,
    PreviousWord,
    NextWord,
    CutStart,
    CutEnd,
    CutPrevious,
    CutNext,
    Yank,
}

pub(super) fn accelerator(field: Field) -> Option<char> {
    BINDINGS
        .iter()
        .find_map(|&(scope, code, _, command)| match (scope, code, command) {
            (Scope::Mnemonic, KeyCode::Char(c), Command::Group(group)) if group == field => Some(c),
            _ => None,
        })
}

impl Scope {
    pub(super) fn event(self, event: &Event) -> Command {
        match event {
            Event::Key(key) => self.resolve(*key),
            _ => Command::Unbound,
        }
    }

    pub(super) fn resolve(self, key: KeyEvent) -> Command {
        let key = match (self, key.code) {
            (Self::Mnemonic, KeyCode::Char(c)) => KeyEvent {
                code: KeyCode::Char(c.to_ascii_lowercase()),
                ..key
            },
            _ => key,
        };
        if let Some((_, _, _, command)) = BINDINGS.iter().find(|(scope, code, mods, _)| {
            *scope == self && *code == key.code && mods.accepts(key.modifiers)
        }) {
            return *command;
        }
        // Printable text and option mnemonics depend on the actual character.
        let KeyCode::Char(c) = key.code else {
            return Command::Unbound;
        };
        let mods = key.modifiers;
        match self {
            Self::Options if KeyModifiers::SHIFT.contains(mods) => Self::Mnemonic.resolve(key),
            Self::Options | Self::OptionText if mods.contains(KeyModifiers::ALT) => {
                Self::Mnemonic.resolve(key)
            }
            Self::Text if !mods.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) => {
                Command::Insert(c)
            }
            _ => Command::Unbound,
        }
    }
}

#[derive(Clone, Copy)]
enum Mods {
    Plain,
    Any,
    Control,
    Shift,
    ControlShift,
    OnlyControl,
    OnlyShift,
    OnlyAlt,
}

impl Mods {
    fn accepts(self, mods: KeyModifiers) -> bool {
        match self {
            Self::Plain => mods.is_empty(),
            Self::Any => true,
            Self::Control => mods.contains(KeyModifiers::CONTROL),
            Self::Shift => mods.contains(KeyModifiers::SHIFT),
            Self::ControlShift => mods.contains(KeyModifiers::CONTROL | KeyModifiers::SHIFT),
            Self::OnlyControl => mods == KeyModifiers::CONTROL,
            Self::OnlyShift => mods == KeyModifiers::SHIFT,
            Self::OnlyAlt => mods == KeyModifiers::ALT,
        }
    }
}

// First match wins: put specific modifiers before the unmodified fallback.
const BINDINGS: &[(Scope, KeyCode, Mods, Command)] = {
    use {Command as C, KeyCode as K, Mods as M, Scope as S};
    &[
        (S::Global, K::Char('c'), M::Control, C::Quit),
        (S::Global, K::Esc, M::Any, C::Escape),
        (S::Global, K::F(1), M::Any, C::Options),
        (S::Global, K::F(2), M::Any, C::Diagnostics),
        (S::Global, K::F(3), M::Any, C::Details),
        (S::Global, K::F(4), M::Any, C::Filename),
        (S::Global, K::F(5), M::Any, C::Help),
        (S::Listing, K::Char('x'), M::OnlyControl, C::ToggleExclusion),
        (S::Listing, K::Char('l'), M::OnlyControl, C::IncludeAll),
        (S::Listing, K::F(6), M::Shift, C::PreviousConflict),
        (S::Listing, K::F(6), M::Any, C::NextConflict),
        (S::Listing, K::Enter, M::Any, C::Apply),
        (S::Listing, K::Char('r'), M::Control, C::Refresh),
        (S::History, K::Up, M::Plain, C::Older),
        (S::History, K::Down, M::Plain, C::Newer),
        (S::Listing, K::Up, M::OnlyAlt, C::Previous),
        (S::Listing, K::Down, M::OnlyAlt, C::Next),
        (S::Listing, K::Up, M::Shift, C::PreviousChange),
        (S::Listing, K::Down, M::Shift, C::NextChange),
        (S::Listing, K::Up, M::Any, C::Previous),
        (S::Listing, K::Down, M::Any, C::Next),
        (S::Details, K::Up, M::Any, C::Previous),
        (S::Details, K::Down, M::Any, C::Next),
        (S::Help, K::Up, M::Any, C::Previous),
        (S::Help, K::Down, M::Any, C::Next),
        (S::Browser, K::Up, M::Any, C::Previous),
        (S::Browser, K::Down, M::Any, C::Next),
        (S::Options, K::Up, M::Any, C::Previous),
        (S::Options, K::Down, M::Any, C::Next),
        (S::OptionText, K::Up, M::Any, C::Previous),
        (S::OptionText, K::Down, M::Any, C::Next),
        (S::Listing, K::PageUp, M::Any, C::PageBack),
        (S::Listing, K::PageDown, M::Any, C::PageForward),
        (S::Diagnostics, K::PageUp, M::Any, C::PageBack),
        (S::Diagnostics, K::PageDown, M::Any, C::PageForward),
        (S::Help, K::PageUp, M::Any, C::PageBack),
        (S::Help, K::PageDown, M::Any, C::PageForward),
        (S::Browser, K::PageUp, M::Any, C::PageBack),
        (S::Browser, K::PageDown, M::Any, C::PageForward),
        (S::Listing, K::Home, M::Control, C::First),
        (S::Listing, K::End, M::Control, C::Last),
        (S::Diagnostics, K::Home, M::Control, C::First),
        (S::Diagnostics, K::End, M::Control, C::Last),
        (S::Help, K::Home, M::Control, C::First),
        (S::Help, K::End, M::Control, C::Last),
        (S::Diagnostics, K::Left, M::OnlyShift, C::ScrollLeft),
        (S::Program, K::Left, M::OnlyControl, C::PreviousInstruction),
        (S::Diagnostics, K::Right, M::OnlyShift, C::ScrollRight),
        (S::Program, K::Right, M::OnlyControl, C::NextInstruction),
        (S::Filename, K::Enter, M::Any, C::Accept),
        (S::Filename, K::BackTab, M::Any, C::FocusPrevious),
        (S::Filename, K::Tab, M::Shift, C::FocusPrevious),
        (S::Filename, K::Tab, M::Any, C::FocusNext),
        (S::Options, K::Enter, M::Any, C::Accept),
        (S::Options, K::BackTab, M::Any, C::FocusPrevious),
        (S::Options, K::Tab, M::Shift, C::FocusPrevious),
        (S::Options, K::Tab, M::Any, C::FocusNext),
        (S::OptionText, K::Enter, M::Any, C::Accept),
        (S::OptionText, K::BackTab, M::Any, C::FocusPrevious),
        (S::OptionText, K::Tab, M::Shift, C::FocusPrevious),
        (S::OptionText, K::Tab, M::Any, C::FocusNext),
        (S::Filename, K::Char('r'), M::Control, C::Restore),
        (S::OptionText, K::Char('u'), M::Control, C::Clear),
        (S::Options, K::Char(' '), M::Any, C::Activate),
        (S::Options, K::Left, M::Any, C::LeftGroup),
        (S::Options, K::Right, M::Any, C::RightGroup),
        (S::Browser, K::Char(' '), M::Any, C::SelectDirectory),
        (S::Browser, K::Enter, M::Any, C::OpenDirectory),
        (S::Browser, K::Right, M::Any, C::Descend),
        (S::Browser, K::Backspace, M::Any, C::Parent),
        (S::Browser, K::Left, M::Any, C::Parent),
        (S::Browser, K::Home, M::Any, C::First),
        (S::Browser, K::End, M::Any, C::Last),
        (S::Tokens, K::Left, M::ControlShift, C::MoveFirst),
        (S::Tokens, K::Left, M::Control, C::MoveLeft),
        (S::Tokens, K::Left, M::Any, C::PreviousToken),
        (S::Tokens, K::Right, M::ControlShift, C::MoveLast),
        (S::Tokens, K::Right, M::Control, C::MoveRight),
        (S::Tokens, K::Right, M::Any, C::NextToken),
        (S::Tokens, K::Home, M::Any, C::First),
        (S::Tokens, K::End, M::Any, C::Last),
        (S::Text, K::Left, M::Any, C::CharLeft),
        (S::Text, K::Right, M::Any, C::CharRight),
        (S::Text, K::Home, M::Any, C::Start),
        (S::Text, K::End, M::Any, C::End),
        (S::Text, K::Backspace, M::Any, C::Backspace),
        (S::Text, K::Delete, M::Any, C::Delete),
        (S::Readline, K::Char('a'), M::OnlyControl, C::Start),
        (S::Readline, K::Char('e'), M::OnlyControl, C::End),
        (S::Readline, K::Char('b'), M::OnlyControl, C::CharLeft),
        (S::Readline, K::Char('f'), M::OnlyControl, C::CharRight),
        (S::Readline, K::Char('h'), M::OnlyControl, C::Backspace),
        (S::Readline, K::Char('d'), M::OnlyControl, C::Delete),
        (S::Readline, K::Char('u'), M::OnlyControl, C::CutStart),
        (S::Readline, K::Char('k'), M::OnlyControl, C::CutEnd),
        (S::Readline, K::Char('w'), M::OnlyControl, C::CutPrevious),
        (S::Readline, K::Char('y'), M::OnlyControl, C::Yank),
        (S::Readline, K::Char('b'), M::OnlyAlt, C::PreviousWord),
        (S::Readline, K::Char('f'), M::OnlyAlt, C::NextWord),
        (S::Readline, K::Char('d'), M::OnlyAlt, C::CutNext),
        (
            S::Mnemonic,
            K::Char('s'),
            M::Any,
            C::Group(Field::Selection),
        ),
        (
            S::Mnemonic,
            K::Char('t'),
            M::Any,
            C::Group(Field::Traversal),
        ),
        (
            S::Mnemonic,
            K::Char('e'),
            M::Any,
            C::Group(Field::Execution),
        ),
        (S::Mnemonic, K::Char('r'), M::Any, C::Group(Field::Sort)),
        (S::Mnemonic, K::Char('o'), M::Any, C::Group(Field::Ordering)),
        (S::Mnemonic, K::Char('p'), M::Any, C::Group(Field::Output)),
        (S::Mnemonic, K::Char('b'), M::Any, C::Group(Field::Sort)),
    ]
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_binding_is_reachable_in_its_scope() {
        for &(scope, code, mods, command) in BINDINGS {
            let modifiers = match mods {
                Mods::Control | Mods::OnlyControl => KeyModifiers::CONTROL,
                Mods::Shift | Mods::OnlyShift => KeyModifiers::SHIFT,
                Mods::ControlShift => KeyModifiers::CONTROL | KeyModifiers::SHIFT,
                Mods::OnlyAlt => KeyModifiers::ALT,
                Mods::Any | Mods::Plain => KeyModifiers::NONE,
            };
            assert_eq!(
                scope.resolve(KeyEvent::new(code, modifiers)),
                command,
                "{scope:?} {code:?}"
            );
        }
    }
}
