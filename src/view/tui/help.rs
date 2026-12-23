//! The help overlay, read off the keymap so it shows the layout's own keys.

use ratatui::layout::{Constraint, Flex, Layout, Margin, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Padding, Paragraph};
use ratatui::Frame;

use super::draw::pane;
use crate::graph::{Dir, Monitor};
use crate::input::keyboard::{bindings, Action};
use crate::session::HelpView;
use crate::spec::{Key, Keymap};
use crate::view::look::Look;

fn label(key: Key) -> String {
    match key {
        Key::Left => "←".to_string(),
        Key::Down => "↓".to_string(),
        Key::Up => "↑".to_string(),
        Key::Right => "→".to_string(),
        Key::PageUp => "pgup".to_string(),
        Key::PageDown => "pgdn".to_string(),
        Key::BackTab => "shift-tab".to_string(),
        key => key.name(),
    }
}

/// Each action's first key, then each one's second, so `h j k l` and
/// `← ↓ ↑ →` read as two sets.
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

fn of(keymap: &Keymap, action: Action) -> &[Key] {
    bindings(&keymap.navigate)
        .into_iter()
        .find_map(|(bound, keys)| (bound == action).then_some(keys))
        .unwrap_or(&[])
}

fn sections(keymap: &Keymap) -> [(&'static str, Vec<(String, &'static str)>); 4] {
    let one = |action| ranked(&[of(keymap, action)]);
    let moves =
        [Dir::Left, Dir::Down, Dir::Up, Dir::Right].map(|dir| of(keymap, Action::Move(dir)));
    let monitor = |monitor| {
        let action = Action::Toggle(monitor);
        (one(action), crate::view::node::word(monitor).0)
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
                (one(Action::Mute), "mute"),
            ],
        ),
        ("VIEW", Monitor::ALL.map(monitor).into()),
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
        (
            "INSTRUMENT",
            vec![
                (one(Action::Instrument), "play"),
                (ranked(&[&keymap.stop]), "stop; twice cuts sound"),
                (ranked(&[&keymap.octave_down]), "octave down"),
                (ranked(&[&keymap.octave_up]), "octave up"),
            ],
        ),
    ]
}

/// A key the layout does not play leaves a gap.
pub(super) fn notes(keymap: &Keymap) -> Vec<String> {
    // a scene with no keyboard keeps a layout's rows but plays none of them
    if keymap.notes.is_empty() {
        return Vec::new();
    }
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

/// Each section's heading and rows; a section with no row is left out.
fn blocks(keymap: &Keymap, look: &Look) -> Vec<(Line<'static>, Vec<Line<'static>>)> {
    let heading = |text: &'static str| {
        Line::from(Span::styled(
            text,
            Style::new()
                .fg(look.color.popup_text)
                .add_modifier(Modifier::BOLD),
        ))
    };
    let key = key_style(look);
    let sections = sections(keymap);
    let width = sections
        .iter()
        .flat_map(|(_, rows)| rows.iter().map(|(keys, _)| keys.chars().count()))
        .max()
        .unwrap_or(0);
    let mut blocks = Vec::new();
    for (head, rows) in sections {
        let rows: Vec<Line> = rows
            .into_iter()
            .filter(|(keys, _)| !keys.is_empty())
            .map(|(keys, what)| {
                Line::from(vec![
                    Span::styled(format!("  {keys:<width$}"), key),
                    Span::raw(format!("   {what}")),
                ])
            })
            .collect();
        blocks.push((heading(head), rows));
    }
    let notes = notes(keymap);
    if let Some((_, instrument)) = blocks.last_mut().filter(|_| !notes.is_empty()) {
        instrument.push(Line::from("  notes"));
        instrument.extend(notes.into_iter().map(|row| Line::from(format!("  {row}"))));
    }
    blocks.retain(|(_, rows)| !rows.is_empty());
    blocks
}

#[cfg(test)]
pub(super) fn lines(keymap: &Keymap, look: &Look) -> Vec<Line<'static>> {
    fit(&blocks(keymap, look), usize::MAX)
}

/// `blocks` spaced when they fit in `room` lines, else without the
/// spacers; what still does not fit scrolls.
fn fit(blocks: &[(Line<'static>, Vec<Line<'static>>)], room: usize) -> Vec<Line<'static>> {
    let packed: usize = blocks.iter().map(|(_, rows)| rows.len() + 1).sum();
    let spaced = packed + blocks.len() <= room;
    let mut out = Vec::new();
    for (head, rows) in blocks {
        out.push(head.clone());
        out.extend(rows.iter().cloned());
        if spaced {
            out.push(Line::default());
        }
    }
    out
}

/// A shortcut key: its color, and bold.
pub(super) fn key_style(look: &Look) -> Style {
    Style::new()
        .fg(look.color.popup_key)
        .add_modifier(Modifier::BOLD)
}

fn closing(keymap: &Keymap, look: &Look) -> Line<'static> {
    let key = key_style(look);
    let names = |keys: &[Key]| {
        keys.iter()
            .map(|&key| label(key))
            .collect::<Vec<_>>()
            .join(" or ")
    };
    let mut spans = Vec::new();
    if !keymap.help.is_empty() {
        spans.push(Span::styled(names(&keymap.help), key));
        spans.push(Span::raw("  close"));
        spans.push(Span::raw("        "));
    }
    let (quit, what) = match keymap.quit.is_empty() {
        true => (&keymap.quit_now, "  quit now"),
        false => (&keymap.quit, "  quit"),
    };
    spans.push(Span::styled(names(quit), key));
    spans.push(Span::raw(what));
    Line::from(spans)
}

/// Dims the frame, then draws help inside `main` from body line `top`,
/// its closing row always last, with a mark on each border past which
/// more lies. Returns the box, where its close hint went, and what it shows.
pub(super) fn overlay(
    frame: &mut Frame,
    main: Rect,
    keymap: &Keymap,
    look: &Look,
    top: usize,
) -> (Rect, Rect, HelpView) {
    let dim = Style::new()
        .fg(look.color.popup_under)
        .add_modifier(Modifier::DIM);
    let whole = frame.area();
    frame.buffer_mut().set_style(whole, dim);

    let closing = closing(keymap, look);
    let room = main.inner(Margin::new(1, 1));
    // two borders and the closing row
    let rows = usize::from(room.height.saturating_sub(3));
    let body = fit(&blocks(keymap, look), rows);
    let window = HelpView {
        top: top.min(body.len().saturating_sub(rows)),
        rows: rows.min(body.len()),
        lines: body.len(),
    };
    let widest = body
        .iter()
        .chain([&closing])
        .map(Line::width)
        .max()
        .unwrap_or(0);
    // two borders and two cells of padding
    let width = u16::try_from(widest + 4).unwrap_or(u16::MAX);
    let height = u16::try_from(window.rows + 3).unwrap_or(u16::MAX);
    let [area] = Layout::horizontal([Constraint::Length(width)])
        .flex(Flex::Center)
        .areas(room);
    let [area] = Layout::vertical([Constraint::Length(height)])
        .flex(Flex::Center)
        .areas(area);

    // ratatui only diffs what a widget touches, so the dim would show through
    frame.render_widget(Clear, area);
    let border = Style::new().fg(look.color.popup_border);
    let block = pane()
        .style(
            Style::new()
                .fg(look.color.popup_text)
                .bg(look.color.popup_background),
        )
        .border_style(border)
        .padding(Padding::horizontal(1))
        .title(Line::from(" help ").style(Style::new().add_modifier(Modifier::BOLD)));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [text, last] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(inner);
    let shown: Vec<Line> = body
        .into_iter()
        .skip(window.top)
        .take(window.rows)
        .collect();
    frame.render_widget(Paragraph::new(shown), text);
    let close = match keymap.help.is_empty() {
        true => Rect::default(),
        false => super::spans_at(last, &closing.spans, 0..2),
    };
    frame.render_widget(closing, last);
    if area.width > 2 {
        let x = area.right() - 2;
        if window.top > 0 {
            frame.buffer_mut().set_string(x, area.y, "▴", border);
        }
        if window.top + window.rows < window.lines {
            frame
                .buffer_mut()
                .set_string(x, area.bottom() - 1, "▾", border);
        }
    }
    (area, close, window)
}
