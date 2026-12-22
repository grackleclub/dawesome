use std::collections::HashMap;
use std::time::Duration;

/// A key a control binding can name. Only the keys a layout can spell, so
/// a layout is described without a terminal library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    Char(char),
    /// a character pressed with ctrl
    Ctrl(char),
    Backspace,
    Delete,
    Enter,
    Tab,
    /// shift with tab, as terminals report it
    BackTab,
    Esc,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
}

impl Key {
    /// As `lua/input/keyboard.lua` names it.
    pub(crate) fn name(self) -> String {
        let name = match self {
            Key::Ctrl(ch) => return format!("ctrl-{ch}"),
            Key::Char(' ') => "space",
            Key::Char(ch) => return ch.to_string(),
            Key::Backspace => "backspace",
            Key::Delete => "delete",
            Key::Enter => "enter",
            Key::Tab => "tab",
            Key::BackTab => "backtab",
            Key::Esc => "esc",
            Key::Up => "up",
            Key::Down => "down",
            Key::Left => "left",
            Key::Right => "right",
            Key::Home => "home",
            Key::End => "end",
            Key::PageUp => "pageup",
            Key::PageDown => "pagedown",
        };
        name.to_string()
    }
}

/// The keys that act in `NAVIGATE` mode, moving focus and toggling monitors.
/// They are never checked against note keys: a note key only plays in
/// `INSTRUMENT`.
#[derive(Clone, Debug, Default)]
pub(crate) struct Navigate {
    pub left: Vec<Key>,
    pub down: Vec<Key>,
    pub up: Vec<Key>,
    pub right: Vec<Key>,
    /// Enters `INSTRUMENT`.
    pub instrument: Vec<Key>,
    pub oscilloscope: Vec<Key>,
    pub spectrograph: Vec<Key>,
    pub gain: Vec<Key>,
    pub tuner: Vec<Key>,
    pub diagnostics: Vec<Key>,
    /// Cycles the log's shown level.
    pub verbosity: Vec<Key>,
    /// Shows the focused node in place of the tree; while one shows, it
    /// unzooms from any mode.
    pub zoom: Vec<Key>,
    /// Acts on what has focus: a voice enters `INSTRUMENT`, the scene title
    /// opens its menu, the open menu picks the scene under its cursor.
    pub select: Vec<Key>,
    /// Focuses the next node with a tap, in node order, wrapping.
    pub next: Vec<Key>,
    /// Focuses the one before.
    pub previous: Vec<Key>,
    /// `rows[n]` focuses row `n + 1`. A row whose key another control took
    /// is `None`, so the rows after it keep their numbers.
    pub rows: Vec<Option<Key>>,
}

/// Characters mapped to MIDI notes, built from `lua/input/keyboard.lua`.
#[derive(Clone)]
pub(crate) struct Keymap {
    pub notes: HashMap<char, u8>,
    /// The layout's name, if the scene gave one.
    pub name: Option<String>,
    /// Physical rows, bottom to top; empty for a layout that writes `notes`.
    pub note_rows: Vec<String>,
    pub octave_up: Vec<Key>,
    pub octave_down: Vec<Key>,
    pub stop: Vec<Key>,
    /// Scroll the log a page or to either end while the diagnostics pane shows
    /// it.
    pub page_up: Vec<Key>,
    pub page_down: Vec<Key>,
    pub scroll_top: Vec<Key>,
    pub scroll_end: Vec<Key>,
    pub help: Vec<Key>,
    pub navigate: Navigate,
    /// Asks before quitting.
    pub quit: Vec<Key>,
    /// Quits without asking.
    pub quit_now: Vec<Key>,
    /// How long a note lasts in `Fixed` gating, from the keyboard's `gate`.
    pub gate: Duration,
    /// In `Fixed` gating, a press of a key this soon after its last press
    /// is taken as autorepeat and ignored, from the keyboard's
    /// `autorepeat_threshold`.
    pub autorepeat: Duration,
    /// A second press of a key this soon after the first is a double tap,
    /// from the keyboard's `doubletap_threshold`. `stop` uses it.
    pub doubletap: Duration,
    /// Every note's velocity: a key has no depth to time, so there is none
    /// to measure. MIDI hardware supplies a real one.
    pub velocity: u8,
    /// The octave shift the keyboard starts at; 0 plays `notes` as written.
    pub octave: i32,
    /// How many octaves the octave keys may move below the start.
    pub octave_low: i32,
    /// How many octaves the octave keys may move above the start.
    pub octave_high: i32,
    /// Every instrument the keyboard is connected to; each key plays them all.
    pub instruments: Vec<usize>,
}
