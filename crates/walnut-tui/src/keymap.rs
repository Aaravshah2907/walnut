//! Key bindings: which key triggers which `Action`, with user overrides from the config file.
//! Keeping this a data table (not a giant `match`) is what makes remapping and the help screen easy.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

// ANCHOR: action
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Quit,
    NextTab,
    PrevTab,
    GotoTab(usize),
    Up,
    Down,
    Left,
    Right,
    Top,
    Bottom,
    PageUp,
    PageDown,
    Search,
    Add,
    Edit,
    Delete,
    ToggleMark,
    ClearMarks,
    Confirm,
    Cancel,
    Help,
    Palette,
    CycleFilter,
    CycleTheme,
    ToggleIcons,
    RefreshRates,
    MarkPaid,
    Undo,
    Yank,
    OpenEditor,
    TogglePrivacy,
    ToggleArchived,
    CycleSort,
    NewTransfer,
    QuickAdd,
    BulkCategory,
    JumpDue,
    MaterializeDue,
}

impl Action {
    /// Stable names used in the config file (`[keys]` table).
    pub const NAMED: [(&'static str, Action); 35] = [
        ("quit", Action::Quit), ("next_tab", Action::NextTab), ("prev_tab", Action::PrevTab),
        ("up", Action::Up), ("down", Action::Down), ("left", Action::Left), ("right", Action::Right),
        ("top", Action::Top), ("bottom", Action::Bottom), ("page_up", Action::PageUp), ("page_down", Action::PageDown),
        ("search", Action::Search), ("add", Action::Add), ("edit", Action::Edit), ("delete", Action::Delete),
        ("toggle_mark", Action::ToggleMark), ("clear_marks", Action::ClearMarks), ("help", Action::Help),
        ("palette", Action::Palette), ("cycle_filter", Action::CycleFilter), ("cycle_theme", Action::CycleTheme),
        ("toggle_icons", Action::ToggleIcons), ("refresh_rates", Action::RefreshRates),
        ("mark_paid", Action::MarkPaid), ("undo", Action::Undo),
        ("yank", Action::Yank), ("open_editor", Action::OpenEditor),
        ("toggle_privacy", Action::TogglePrivacy), ("toggle_archived", Action::ToggleArchived),
        ("cycle_sort", Action::CycleSort), ("new_transfer", Action::NewTransfer), ("quick_add", Action::QuickAdd),
        ("bulk_category", Action::BulkCategory),
        ("jump_due", Action::JumpDue), ("materialize_due", Action::MaterializeDue),
    ];

    pub fn from_name(name: &str) -> Option<Action> {
        Self::NAMED.iter().find(|(n, _)| *n == name).map(|(_, a)| *a)
    }

    pub fn description(self) -> &'static str {
        match self {
            Action::Quit => "Quit",
            Action::NextTab => "Next tab",
            Action::PrevTab => "Previous tab",
            Action::GotoTab(_) => "Go to tab",
            Action::Up => "Move up",
            Action::Down => "Move down",
            Action::Left => "Previous value / pan left",
            Action::Right => "Next value / pan right",
            Action::Top => "Jump to top",
            Action::Bottom => "Jump to bottom",
            Action::PageUp => "Page up",
            Action::PageDown => "Page down",
            Action::Search => "Search transactions",
            Action::Add => "Add a transaction",
            Action::Edit => "Edit / open",
            Action::Delete => "Delete",
            Action::ToggleMark => "Mark / unmark for bulk actions",
            Action::ClearMarks => "Clear marks and search",
            Action::Confirm => "Confirm",
            Action::Cancel => "Cancel",
            Action::Help => "Show this help",
            Action::Palette => "Command palette",
            Action::CycleFilter => "Cycle filter (all, expense, income, upcoming)",
            Action::CycleTheme => "Cycle theme",
            Action::ToggleIcons => "Cycle icon style (emoji, Nerd Font, symbols)",
            Action::RefreshRates => "Refresh exchange rates",
            Action::MarkPaid => "Mark upcoming item as paid",
            Action::Undo => "Undo last change",
            Action::Yank => "Yank / copy transaction details to clipboard",
            Action::OpenEditor => "Open external $EDITOR for note",
            Action::TogglePrivacy => "Toggle privacy mode (mask amounts)",
            Action::ToggleArchived => "Toggle showing archived accounts",
            Action::CycleSort => "Cycle sorting order",
            Action::NewTransfer => "Transfer money between accounts",
            Action::QuickAdd => "Quick-add transaction (1-line parser)",
            Action::BulkCategory => "Set category / subcategory for marked or selected",
            Action::JumpDue => "Jump to due / upcoming transactions",
            Action::MaterializeDue => "Materialize due recurring transactions",
        }
    }
}
// ANCHOR_END: action

// ANCHOR: binding
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyBinding {
    pub code: KeyCode,
    pub mods: KeyModifiers,
}

impl KeyBinding {
    pub const fn new(code: KeyCode, mods: KeyModifiers) -> Self {
        KeyBinding { code, mods }
    }

    /// Parse `"q"`, `"G"`, `"ctrl-p"`, `"shift-tab"`, `"enter"`, `"pagedown"`, `"f1"`, ...
    pub fn parse(text: &str) -> Option<KeyBinding> {
        let mut mods = KeyModifiers::NONE;
        let mut parts: Vec<&str> = text.split('-').collect();
        if text == "-" {
            return Some(KeyBinding::new(KeyCode::Char('-'), mods));
        }
        let key = parts.pop()?;
        for m in parts {
            mods |= match m.to_ascii_lowercase().as_str() {
                "ctrl" => KeyModifiers::CONTROL,
                "alt" => KeyModifiers::ALT,
                "shift" => KeyModifiers::SHIFT,
                _ => return None,
            };
        }
        let code = match key.to_ascii_lowercase().as_str() {
            "enter" => KeyCode::Enter,
            "esc" => KeyCode::Esc,
            "tab" if mods.contains(KeyModifiers::SHIFT) => KeyCode::BackTab,
            "tab" => KeyCode::Tab,
            "backtab" => KeyCode::BackTab,
            "space" => KeyCode::Char(' '),
            "up" => KeyCode::Up,
            "down" => KeyCode::Down,
            "left" => KeyCode::Left,
            "right" => KeyCode::Right,
            "home" => KeyCode::Home,
            "end" => KeyCode::End,
            "pageup" => KeyCode::PageUp,
            "pagedown" => KeyCode::PageDown,
            "backspace" => KeyCode::Backspace,
            "delete" => KeyCode::Delete,
            k if k.len() > 1 && k.starts_with('f') && k[1..].parse::<u8>().is_ok() => KeyCode::F(k[1..].parse().ok()?),
            _ if key.chars().count() == 1 => KeyCode::Char(key.chars().next()?),
            _ => return None,
        };
        // BackTab already implies shift; for characters the case carries the shift ("G").
        if code == KeyCode::BackTab || matches!(code, KeyCode::Char(_)) {
            mods.remove(KeyModifiers::SHIFT);
        }
        Some(KeyBinding::new(code, mods))
    }

    pub fn matches(&self, key: &KeyEvent) -> bool {
        let mut mods = key.modifiers;
        if matches!(key.code, KeyCode::Char(_) | KeyCode::BackTab) {
            mods.remove(KeyModifiers::SHIFT); // 'G' already says shift
        }
        key.code == self.code && mods == self.mods
    }

    pub fn label(&self) -> String {
        let key = match self.code {
            KeyCode::Char(' ') => "Space".to_string(),
            KeyCode::Char(c) => c.to_string(),
            KeyCode::Enter => "Enter".into(),
            KeyCode::Esc => "Esc".into(),
            KeyCode::Tab => "Tab".into(),
            KeyCode::BackTab => "Shift-Tab".into(),
            KeyCode::Up => "↑".into(),
            KeyCode::Down => "↓".into(),
            KeyCode::Left => "←".into(),
            KeyCode::Right => "→".into(),
            KeyCode::PageUp => "PgUp".into(),
            KeyCode::PageDown => "PgDn".into(),
            other => format!("{other:?}"),
        };
        if self.mods.contains(KeyModifiers::CONTROL) { format!("Ctrl-{key}") } else { key }
    }
}
// ANCHOR_END: binding

// ANCHOR: keymap
#[derive(Debug, Clone)]
pub struct Keymap {
    bindings: Vec<(KeyBinding, Action)>,
}

impl Default for Keymap {
    fn default() -> Self {
        let mut km = Keymap { bindings: Vec::new() };
        let table: &[(&str, Action)] = &[
            ("q", Action::Quit), ("ctrl-c", Action::Quit), ("tab", Action::NextTab), ("shift-tab", Action::PrevTab),
            ("]", Action::NextTab), ("[", Action::PrevTab), ("1", Action::GotoTab(0)), ("2", Action::GotoTab(1)),
            ("3", Action::GotoTab(2)), ("4", Action::GotoTab(3)), ("5", Action::GotoTab(4)), ("6", Action::GotoTab(5)),
            ("7", Action::GotoTab(6)), ("8", Action::GotoTab(7)),
            ("j", Action::Down), ("down", Action::Down), ("k", Action::Up), ("up", Action::Up),
            ("h", Action::Left), ("left", Action::Left), ("l", Action::Right), ("right", Action::Right),
            ("g", Action::Top), ("home", Action::Top), ("G", Action::Bottom), ("end", Action::Bottom),
            ("ctrl-u", Action::PageUp), ("pageup", Action::PageUp), ("ctrl-d", Action::PageDown),
            ("pagedown", Action::PageDown), ("/", Action::Search), ("a", Action::Add), ("A", Action::QuickAdd), ("T", Action::NewTransfer), ("e", Action::Edit),
            ("enter", Action::Confirm), ("d", Action::Delete), ("space", Action::ToggleMark), ("x", Action::ToggleMark),
            ("esc", Action::ClearMarks), ("?", Action::Help), (":", Action::Palette), ("ctrl-p", Action::Palette),
            ("f", Action::CycleFilter), ("t", Action::CycleTheme), ("i", Action::ToggleIcons),
            ("r", Action::RefreshRates), ("p", Action::MarkPaid), ("u", Action::Undo), ("c", Action::BulkCategory),
            ("J", Action::JumpDue), ("M", Action::MaterializeDue),
            ("y", Action::Yank), ("ctrl-e", Action::OpenEditor),
            ("f2", Action::TogglePrivacy), ("P", Action::TogglePrivacy),
            ("v", Action::ToggleArchived), ("s", Action::CycleSort),
        ];
        for (key, action) in table {
            km.bindings.push((KeyBinding::parse(key).expect("built-in key names are valid"), *action));
        }
        km
    }
}

impl Keymap {
    pub fn action(&self, key: &KeyEvent) -> Option<Action> {
        self.bindings.iter().find(|(b, _)| b.matches(key)).map(|(_, a)| *a)
    }

    /// Replace every binding of the named actions with the user's keys (`[keys]` in the config file).
    /// Returns a message for each entry that could not be understood.
    pub fn apply_overrides<'a>(&mut self, entries: impl IntoIterator<Item = (&'a String, &'a Vec<String>)>) -> Vec<String> {
        let mut problems = Vec::new();
        for (name, keys) in entries {
            let Some(action) = Action::from_name(name) else {
                problems.push(format!("unknown action {name:?}"));
                continue;
            };
            let parsed: Vec<KeyBinding> = keys.iter().filter_map(|k| KeyBinding::parse(k)).collect();
            if parsed.len() != keys.len() {
                problems.push(format!("some keys for {name:?} are not valid"));
                continue;
            }
            self.bindings.retain(|(_, a)| *a != action);
            self.bindings.extend(parsed.into_iter().map(|b| (b, action)));
        }
        problems
    }

    pub fn keys_for(&self, action: Action) -> Vec<String> {
        self.bindings.iter().filter(|(_, a)| *a == action).map(|(b, _)| b.label()).collect()
    }

    /// (keys, description) rows for the help screen.
    pub fn help_rows(&self) -> Vec<(String, &'static str)> {
        let mut rows = Vec::new();
        for (_, action) in Action::NAMED {
            let keys = self.keys_for(action);
            if !keys.is_empty() {
                rows.push((keys.join(" / "), action.description()));
            }
        }
        rows
    }
}
// ANCHOR_END: keymap

#[cfg(test)]
mod tests {
    use ratatui::crossterm::event::KeyEventKind;

    use super::*;

    fn key(code: KeyCode, mods: KeyModifiers) -> KeyEvent {
        KeyEvent { code, modifiers: mods, kind: KeyEventKind::Press, state: ratatui::crossterm::event::KeyEventState::NONE }
    }

    #[test]
    fn parses_key_names() {
        assert_eq!(KeyBinding::parse("ctrl-p"), Some(KeyBinding::new(KeyCode::Char('p'), KeyModifiers::CONTROL)));
        assert_eq!(KeyBinding::parse("G"), Some(KeyBinding::new(KeyCode::Char('G'), KeyModifiers::NONE)));
        assert_eq!(KeyBinding::parse("shift-tab").unwrap().code, KeyCode::BackTab);
        assert_eq!(KeyBinding::parse("f5").unwrap().code, KeyCode::F(5));
        assert_eq!(KeyBinding::parse("nonsense-key"), None);
    }

    #[test]
    fn default_keymap_resolves_actions() {
        let km = Keymap::default();
        assert_eq!(km.action(&key(KeyCode::Char('j'), KeyModifiers::NONE)), Some(Action::Down));
        assert_eq!(km.action(&key(KeyCode::Char('G'), KeyModifiers::SHIFT)), Some(Action::Bottom));
        assert_eq!(km.action(&key(KeyCode::Char('c'), KeyModifiers::CONTROL)), Some(Action::Quit));
        assert_eq!(km.action(&key(KeyCode::Char('z'), KeyModifiers::NONE)), None);
    }

    #[test]
    fn overrides_replace_bindings() {
        let mut km = Keymap::default();
        let custom = [("quit".to_string(), vec!["ctrl-q".to_string()]), ("bogus".to_string(), vec![])];
        let problems = km.apply_overrides(custom.iter().map(|(n, k)| (n, k)));
        assert_eq!(problems.len(), 1);
        assert_eq!(km.action(&key(KeyCode::Char('q'), KeyModifiers::NONE)), None);
        assert_eq!(km.action(&key(KeyCode::Char('q'), KeyModifiers::CONTROL)), Some(Action::Quit));
    }
}
