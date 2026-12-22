use super::*;

/// The terminal's key as the keyboard reads it; `None` for a key no binding
/// can name, which no binding could have matched.
pub(super) fn stroke(event: KeyEvent) -> Option<Stroke> {
    Some(Stroke {
        key: key(event.code)?,
        kind: match event.kind {
            KeyEventKind::Press => Kind::Press,
            KeyEventKind::Release => Kind::Release,
            KeyEventKind::Repeat => Kind::Repeat,
        },
        ctrl: event.modifiers.contains(KeyModifiers::CONTROL),
    })
}

pub(super) fn key(code: KeyCode) -> Option<Key> {
    Some(match code {
        KeyCode::Char(ch) => Key::Char(ch),
        KeyCode::Backspace => Key::Backspace,
        KeyCode::Delete => Key::Delete,
        KeyCode::Enter => Key::Enter,
        KeyCode::Tab => Key::Tab,
        KeyCode::BackTab => Key::BackTab,
        KeyCode::Esc => Key::Esc,
        KeyCode::Up => Key::Up,
        KeyCode::Down => Key::Down,
        KeyCode::Left => Key::Left,
        KeyCode::Right => Key::Right,
        KeyCode::Home => Key::Home,
        KeyCode::End => Key::End,
        KeyCode::PageUp => Key::PageUp,
        KeyCode::PageDown => Key::PageDown,
        _ => return None,
    })
}

/// A binding as settings.lua names it, the same on every platform.
pub(super) fn label(key: Key) -> String {
    key.name()
}

/// The terminal's code for `key`, modifiers aside.
#[cfg(test)]
pub(super) fn code(key: Key) -> KeyCode {
    match key {
        Key::Char(ch) | Key::Ctrl(ch) => KeyCode::Char(ch),
        Key::Backspace => KeyCode::Backspace,
        Key::Delete => KeyCode::Delete,
        Key::Enter => KeyCode::Enter,
        Key::Tab => KeyCode::Tab,
        Key::BackTab => KeyCode::BackTab,
        Key::Esc => KeyCode::Esc,
        Key::Up => KeyCode::Up,
        Key::Down => KeyCode::Down,
        Key::Left => KeyCode::Left,
        Key::Right => KeyCode::Right,
        Key::Home => KeyCode::Home,
        Key::End => KeyCode::End,
        Key::PageUp => KeyCode::PageUp,
        Key::PageDown => KeyCode::PageDown,
    }
}
