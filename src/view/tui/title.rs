//! Pane titles that name the key which acts on them.

use super::*;

/// ` word `, its key drawn in `style`: in place when it is a letter of
/// the word, otherwise before it, as `x word`. Plain when unbound.
pub(super) fn keyed(word: &str, key: Option<Key>, style: Style) -> Line<'static> {
    let at = match key {
        Some(Key::Char(ch)) => word.char_indices().find(|&(_, c)| c == ch),
        _ => None,
    };
    match (key, at) {
        (None, _) => Line::from(format!(" {word} ")),
        (Some(_), Some((i, ch))) => {
            let after = i + ch.len_utf8();
            Line::from(vec![
                Span::raw(format!(" {}", &word[..i])),
                Span::styled(word[i..after].to_string(), style),
                Span::raw(format!("{} ", &word[after..])),
            ])
        }
        (Some(key), None) => prefixed(word, key, style),
    }
}

/// ` x word `, the key `x` drawn in `style`.
pub(super) fn prefixed(word: &str, key: Key, style: Style) -> Line<'static> {
    Line::from(vec![
        Span::raw(" "),
        Span::styled(label(key), style),
        Span::raw(format!(" {word} ")),
    ])
}

/// How a shortcut key draws in `mode`: in its colour in `NORMAL`, plain in
/// `INSTRUMENT`, where it is a note key.
pub(super) fn shortcut(mode: Mode, look: &Look) -> Style {
    match mode {
        Mode::Normal => Style::new().fg(look.shortcut),
        Mode::Instrument => Style::new(),
    }
}
