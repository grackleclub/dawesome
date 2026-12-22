//! The help overlay, read off the keymap so it shows the layout's own keys.

use ratatui::layout::{Constraint, Flex, Layout, Margin, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Padding, Paragraph};
use ratatui::Frame;

use super::draw::pane;
use super::{POPUP_FILL, POPUP_INK};
use crate::input::keyboard::{bindings, Action};
use crate::spec::{Key, Keymap};
use crate::tree::{Dir, Monitor};
use crate::view::look::Look;

/// How help names a key: arrows as arrows, page keys short.
fn label(key: Key) -> String {
    match key {
        Key::Left => "←".to_string(),
        Key::Down => "↓".to_string(),
        Key::Up => "↑".to_string(),
        Key::Right => "→".to_string(),
        Key::PageUp => "pgup".to_string(),
        Key::PageDown => "pgdn".to_string(),
        key => key.name(),
    }
}

/// Each action's first key, then each one's second, and so on, so
/// `h j k l` and `← ↓ ↑ →` read as two sets.
fn ranked(keys: &[&[Key]]) -> String {
    let deepest = keys.iter().map(|keys| keys.len()).max().unwrap_or(0);
    (0..deepest)
        .map(|rank| {
            keys.iter()
                .filter_map(|keys| keys.get(rank).copied().map(label))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("  ")
}

/// `1-9` for a run of digits, else each key, `—` for one another took.
fn rows(keymap: &Keymap) -> String {
    let rows = &keymap.navigate.rows;
    let chars: Option<Vec<char>> = rows
        .iter()
        .map(|key| match key {
            Some(Key::Char(ch)) => Some(*ch),
            _ => None,
        })
        .collect();
    if let Some(chars) = chars.filter(|chars| chars.len() > 1) {
        let run = chars
            .windows(2)
            .all(|pair| pair[1] as u32 == pair[0] as u32 + 1);
        if run {
            return format!("{}-{}", chars[0], chars[chars.len() - 1]);
        }
    }
    rows.iter()
        .map(|key| key.map_or_else(|| "—".to_string(), label))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The keys of NAVIGATE's `action`, from the one binding table.
fn of(keymap: &Keymap, action: Action) -> &[Key] {
    bindings(&keymap.navigate)
        .into_iter()
        .find_map(|(bound, keys)| (bound == action).then_some(keys))
        .unwrap_or(&[])
}

/// Each section's heading and its rows of keys and what they do.
fn sections(keymap: &Keymap) -> [(&'static str, Vec<(String, &'static str)>); 4] {
    let one = |action| ranked(&[of(keymap, action)]);
    let moves =
        [Dir::Left, Dir::Down, Dir::Up, Dir::Right].map(|dir| of(keymap, Action::Move(dir)));
    let monitor = |monitor| {
        let action = Action::Toggle(monitor);
        (one(action), super::draw::action_words(action))
    };
    [
        (
            "NAVIGATE",
            vec![
                (ranked(&moves), "move"),
                (
                    ranked(&[
                        of(keymap, Action::Next(true)),
                        of(keymap, Action::Next(false)),
                    ]),
                    "next, previous monitor",
                ),
                (rows(keymap), "row"),
                (one(Action::Select), "select"),
                (one(Action::Zoom), "zoom"),
            ],
        ),
        (
            "INSTRUMENT",
            vec![
                (one(Action::Instrument), "play the focused voice"),
                (ranked(&[&keymap.stop]), "stop; twice cuts sound"),
                (
                    ranked(&[&keymap.octave_down, &keymap.octave_up]),
                    "octave down, up",
                ),
            ],
        ),
        (
            "VIEW",
            vec![
                monitor(Monitor::Oscilloscope),
                monitor(Monitor::Spectrograph),
                monitor(Monitor::Gain),
                monitor(Monitor::Tuner),
            ],
        ),
        (
            "DIAGNOSTICS",
            vec![
                (one(Action::Diagnostics), "show or hide the pane"),
                (one(Action::Verbosity), "verbosity"),
                (
                    ranked(&[
                        &keymap.page_up,
                        &keymap.page_down,
                        &keymap.scroll_top,
                        &keymap.scroll_end,
                    ]),
                    "scroll the log",
                ),
            ],
        ),
    ]
}

/// The note keys as the physical keyboard holds them, top row first, each
/// row a cell further in. A key the layout does not play leaves a gap.
pub(super) fn notes(keymap: &Keymap) -> Vec<String> {
    if keymap.note_rows.is_empty() {
        let mut played: Vec<(u8, char)> =
            keymap.notes.iter().map(|(&ch, &note)| (note, ch)).collect();
        played.sort_unstable();
        if played.is_empty() {
            return Vec::new();
        }
        let keys: Vec<String> = played.iter().map(|(_, ch)| ch.to_string()).collect();
        return vec![format!("  {}", keys.join(" "))];
    }
    keymap
        .note_rows
        .iter()
        .rev()
        .enumerate()
        .map(|(i, row)| {
            let keys: Vec<String> = row
                .chars()
                .map(|ch| match keymap.notes.contains_key(&ch) {
                    true => ch.to_string(),
                    false => " ".to_string(),
                })
                .collect();
            format!("{}{}", " ".repeat(2 + i), keys.join(" "))
                .trim_end()
                .to_string()
        })
        .collect()
}

/// Help's rows: each section under its heading, then the notes.
pub(super) fn lines(keymap: &Keymap, look: &Look) -> Vec<Line<'static>> {
    let heading =
        |text: &'static str| Line::from(Span::styled(text, Style::new().fg(look.shortcut)));
    let sections = sections(keymap);
    let width = sections
        .iter()
        .flat_map(|(_, rows)| rows.iter().map(|(keys, _)| keys.chars().count()))
        .max()
        .unwrap_or(0);
    let mut lines = Vec::new();
    for (head, rows) in sections {
        lines.push(heading(head));
        for (keys, what) in rows.into_iter().filter(|(keys, _)| !keys.is_empty()) {
            lines.push(Line::from(format!("  {keys:<width$}   {what}")));
        }
        lines.push(Line::default());
    }
    let notes = notes(keymap);
    if !notes.is_empty() {
        lines.push(heading("NOTES"));
        lines.extend(notes.into_iter().map(Line::from));
        lines.push(Line::default());
    }
    lines
}

/// How to close help and how to quit, keys in the shortcut colour.
fn closing(keymap: &Keymap, look: &Look) -> Line<'static> {
    let key = Style::new().fg(look.shortcut);
    let names = |keys: &[Key]| {
        keys.iter()
            .map(|&key| label(key))
            .collect::<Vec<_>>()
            .join(" or ")
    };
    let mut spans = Vec::new();
    if !keymap.help.is_empty() {
        spans.push(Span::styled(names(&keymap.help), key));
        spans.push(Span::raw("  close        "));
    }
    let (quit, what) = match keymap.quit.is_empty() {
        true => (&keymap.quit_now, "  quit now"),
        false => (&keymap.quit, "  quit"),
    };
    spans.push(Span::styled(names(quit), key));
    spans.push(Span::raw(what));
    Line::from(spans)
}

/// Dims the frame, then draws help inside `main`, as tall as it needs and
/// cut to fit, its closing row always last. Returns the box.
pub(super) fn overlay(frame: &mut Frame, main: Rect, keymap: &Keymap, look: &Look) -> Rect {
    let dim = Style::new().fg(look.dim).add_modifier(Modifier::DIM);
    let whole = frame.area();
    frame.buffer_mut().set_style(whole, dim);

    let body = lines(keymap, look);
    let closing = closing(keymap, look);
    let room = main.inner(Margin::new(1, 1));
    let widest = body
        .iter()
        .chain([&closing])
        .map(Line::width)
        .max()
        .unwrap_or(0);
    // two borders and two cells of padding
    let width = u16::try_from(widest + 4).unwrap_or(u16::MAX);
    let height = u16::try_from(body.len() + 3).unwrap_or(u16::MAX);
    let [area] = Layout::horizontal([Constraint::Length(width)])
        .flex(Flex::Center)
        .areas(room);
    let [area] = Layout::vertical([Constraint::Length(height)])
        .flex(Flex::Center)
        .areas(area);

    // ratatui only diffs what a widget touches, so the dim would show through
    frame.render_widget(Clear, area);
    let block = pane()
        .style(Style::new().fg(POPUP_INK).bg(POPUP_FILL))
        .padding(Padding::horizontal(1))
        .title(Line::from(" help ").style(Style::new().add_modifier(Modifier::BOLD)));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [text, last] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(inner);
    frame.render_widget(Paragraph::new(body), text);
    frame.render_widget(closing, last);
    area
}
