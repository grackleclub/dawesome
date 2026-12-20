use ratatui::widgets::{List, ListItem, ListState};

use super::*;

/// The first instrument the picker shows in `rows` rows, so `cursor` is
/// always in view.
pub(super) fn first(cursor: usize, rows: u16) -> usize {
    (cursor + 1).saturating_sub(usize::from(rows))
}

/// Built each frame from `picker`, so drawing keeps no state of its own.
pub(super) fn picker_state(picker: &Picker, rows: u16) -> ListState {
    ListState::default()
        .with_selected(Some(picker.cursor))
        .with_offset(first(picker.cursor, rows))
}

/// The instruments, the picked one marked and the cursor highlighted while
/// the picker has focus.
pub(super) fn picker(names: &[String], picker: &Picker, focus: Focus) -> List<'static> {
    let items = names.iter().enumerate().map(|(index, name)| {
        let item = ListItem::new(format!("{}{name}", mark(index == picker.picked)));
        if index == picker.picked {
            item.style(Style::new().fg(Color::Green))
        } else {
            item
        }
    });
    let cursor = match focus {
        Focus::Picker => Style::new().add_modifier(Modifier::REVERSED),
        Focus::Log | Focus::None => Style::new(),
    };
    List::new(items).highlight_style(cursor)
}

/// The scenes, the playing one marked and the cursor highlighted.
pub(super) fn scene_list(names: &[String], menu: &Menu) -> List<'static> {
    let items = names.iter().enumerate().map(|(index, name)| {
        let playing = menu.current == Some(index);
        let item = ListItem::new(format!("{}{name}", mark(playing)));
        match playing {
            true => item.style(Style::new().fg(Color::Green)),
            false => item,
        }
    });
    List::new(items).highlight_style(Style::new().add_modifier(Modifier::REVERSED))
}

fn mark(picked: bool) -> &'static str {
    if picked {
        "▸ "
    } else {
        "  "
    }
}
