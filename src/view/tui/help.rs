//! The help overlay, read off the keymap so it shows the layout's own keys.

use ratatui::layout::{Constraint, Flex, Layout, Margin, Rect};
use ratatui::style::{Color, Modifier, Style};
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

/// The note keys by row, top row first, each starting at the same column;
/// a key the layout does not play is `None`.
pub(super) fn layout(keymap: &Keymap) -> Vec<Vec<Option<char>>> {
    // a scene with no keyboard keeps a layout's rows but plays none of them
    if keymap.notes.is_empty() {
        return Vec::new();
    }
    if keymap.note_rows.is_empty() {
        let mut played: Vec<(u8, char)> =
            keymap.notes.iter().map(|(&ch, &note)| (note, ch)).collect();
        played.sort_unstable();
        return vec![played.into_iter().map(|(_, ch)| Some(ch)).collect()];
    }
    keymap
        .note_rows
        .iter()
        .rev()
        .map(|row| {
            row.chars()
                .map(|ch| keymap.notes.contains_key(&ch).then_some(ch))
                .collect()
        })
        .collect()
}

/// The note keys by row as text, a gap where a key is not played.
pub(super) fn notes(keymap: &Keymap) -> Vec<String> {
    layout(keymap)
        .into_iter()
        .map(|row| {
            let keys: Vec<String> = row
                .into_iter()
                .map(|ch| ch.map_or_else(|| " ".to_string(), String::from))
                .collect();
            keys.join(" ").trim_end().to_string()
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
    let notes = notes(keymap);
    let width = sections
        .iter()
        .flat_map(|(_, rows)| rows.iter().map(|(keys, _)| keys.chars().count()))
        .chain(notes.iter().map(|row| row.chars().count()))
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
    if let Some((_, instrument)) = blocks.last_mut().filter(|_| !notes.is_empty()) {
        let word = Style::new().fg(look.color.popup_text);
        for (i, row) in notes.iter().enumerate() {
            let mut spans = keyed(&format!("  {row}"), key);
            if i == 0 {
                let pad = width - row.chars().count();
                spans.push(Span::raw(format!("{}   ", " ".repeat(pad))));
                spans.push(Span::styled("notes", word));
            }
            instrument.push(Line::from(spans));
        }
    }
    blocks.retain(|(_, rows)| !rows.is_empty());
    blocks
}

/// `row` with each key in `key` and the gaps between them plain.
fn keyed(row: &str, key: Style) -> Vec<Span<'static>> {
    row.chars()
        .map(|ch| match ch {
            ' ' => Span::raw(" "),
            ch => Span::styled(ch.to_string(), key),
        })
        .collect()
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

fn key_style(look: &Look) -> Style {
    crate::view::look::shortcut(look.color.popup_key)
}

/// The bottom border's hints: the help keys and `close` on the left
/// (none without a help key), `q quit` on the right.
fn hints(keymap: &Keymap, look: &Look) -> (Line<'static>, Line<'static>) {
    let key = key_style(look);
    let word = Style::new().fg(look.color.popup_text);
    let hint = |keys: String, what: &'static str| {
        Line::from(vec![
            Span::raw(" "),
            Span::styled(keys, key),
            Span::styled(what, word),
            Span::raw(" "),
        ])
    };
    let help: Vec<String> = keymap.help.iter().map(|&key| label(key)).collect();
    let close = match help.is_empty() {
        true => Line::default(),
        false => hint(help.join(" "), " close"),
    };
    (close, hint("q".to_string(), " quit"))
}

/// Grays out the whole frame under a popup. A background of a cell's own,
/// as the MIDI strip's, gives way to the theme's, or it would stay lit.
pub(super) fn dim(frame: &mut Frame, look: &Look) {
    let gray = Style::new()
        .fg(look.color.popup_under)
        .bg(look.color.background.unwrap_or(Color::Reset))
        .add_modifier(Modifier::DIM);
    let whole = frame.area();
    frame.buffer_mut().set_style(whole, gray);
}

/// Where `help` drew its box and border hints, and what it shows.
pub(crate) struct Placed {
    pub(crate) area: Rect,
    pub(crate) close: Rect,
    pub(crate) quit: Rect,
    pub(crate) view: HelpView,
}

/// Dims the frame, then draws help inside `main` from body line `top`,
/// with its close and quit hints on the bottom border and a mark on each
/// border past which more lies.
pub(super) fn overlay(
    frame: &mut Frame,
    main: Rect,
    keymap: &Keymap,
    look: &Look,
    top: usize,
) -> Placed {
    dim(frame, look);

    let (close, quit) = hints(keymap, look);
    let room = main.inner(Margin::new(1, 1));
    let rows = usize::from(room.height.saturating_sub(2));
    let body = fit(&blocks(keymap, look), rows);
    let view = HelpView {
        top: top.min(body.len().saturating_sub(rows)),
        rows: rows.min(body.len()),
        lines: body.len(),
    };
    // the bottom border holds a corner, both hints, and `─▾─┘`
    let hinted = close.width() + quit.width() + 2;
    let widest = body.iter().map(Line::width).max().unwrap_or(0).max(hinted);
    // two borders and two cells of padding
    let width = u16::try_from(widest + 4).unwrap_or(u16::MAX);
    let height = u16::try_from(view.rows + 2).unwrap_or(u16::MAX);
    let [area] = Layout::horizontal([Constraint::Length(width)])
        .flex(Flex::Center)
        .areas(room);
    let [mut area] = Layout::vertical([Constraint::Length(height)])
        .flex(Flex::Center)
        .areas(area);
    // a row above center, when there is one to take
    area.y = area.y.saturating_sub(1).max(room.y);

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
    let shown: Vec<Line> = body.into_iter().skip(view.top).take(view.rows).collect();
    frame.render_widget(Paragraph::new(shown), inner);

    let mut placed = Placed {
        area,
        close: Rect::default(),
        quit: Rect::default(),
        view,
    };
    if area.width <= 2 || area.height < 2 {
        return placed;
    }
    let bottom = area.bottom() - 1;
    let x = area.right() - 2;
    if view.top > 0 {
        frame.buffer_mut().set_string(x, area.y, "▴", border);
    }
    if view.top + view.rows < view.lines {
        frame.buffer_mut().set_string(x, bottom, "▾", border);
    }
    let left = Rect::new(area.x + 1, bottom, area.width - 2, 1);
    let quit_x = area
        .right()
        .saturating_sub(3 + u16::try_from(quit.width()).unwrap_or(u16::MAX))
        .max(left.x);
    let right = Rect::new(quit_x, bottom, area.right() - 1 - quit_x, 1);
    if close.width() > 0 {
        placed.close = super::spans_at(left, &close.spans, 1..3);
        frame
            .buffer_mut()
            .set_line(left.x, bottom, &close, left.width);
    }
    placed.quit = super::spans_at(right, &quit.spans, 1..3);
    frame
        .buffer_mut()
        .set_line(right.x, bottom, &quit, right.width);
    placed
}
