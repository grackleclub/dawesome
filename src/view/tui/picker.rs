use super::*;

/// The first instrument the picker shows in `rows` rows, so `cursor` is
/// always in view.
pub(super) fn first(cursor: usize, rows: u16) -> usize {
    (cursor + 1).saturating_sub(usize::from(rows))
}

/// The instruments from the one `first` gives, the picked one marked and
/// the cursor highlighted while the picker has focus.
pub(super) fn picker(
    names: &[String],
    picker: &Picker,
    focus: Focus,
    rows: u16,
) -> Paragraph<'static> {
    let lines = names
        .iter()
        .enumerate()
        .skip(first(picker.cursor, rows))
        .take(usize::from(rows))
        .map(|(index, name)| {
            let mark = if index == picker.picked { "▸ " } else { "  " };
            let line = Line::from(format!("{mark}{name}"));
            let line = match index == picker.picked {
                true => line.style(Style::new().fg(Color::Green)),
                false => line,
            };
            match focus == Focus::Picker && index == picker.cursor {
                true => line.patch_style(Modifier::REVERSED),
                false => line,
            }
        });
    Paragraph::new(lines.collect::<Vec<_>>())
}
