use ratatui::style::Style;

use super::*;
use crate::input::midi::Pressed;
use crate::spec::Event;

fn down(notes: &[u8]) -> u128 {
    notes.iter().fold(0, |down, &note| down | 1 << note)
}

/// Indexes lit as `kind`.
fn lit_as(lit: &[Lit; KEYS], kind: Lit) -> Vec<usize> {
    (0..KEYS).filter(|&i| lit[i] == kind).collect()
}

fn look() -> Look {
    Look::new(&crate::script::config_defaults().tui)
}

/// Each cell of `row`: its symbol and style.
fn cells(row: &Row) -> Vec<(String, Style)> {
    let line = row.styled.as_ref().expect("a styled row");
    line.spans
        .iter()
        .flat_map(|span| {
            let style = line.style.patch(span.style);
            span.content.chars().map(move |ch| (ch.to_string(), style))
        })
        .collect()
}

#[test]
fn nothing_held_lights_nothing() {
    assert_eq!(lit(0, 4), [Lit::Off; KEYS]);
}

#[test]
fn held_notes_light_their_keys() {
    let lit = lit(down(&[60, 64, 67, 84]), 4);
    assert_eq!(lit_as(&lit, Lit::Pressed), [0, 4, 7, 24]);
    assert!(lit_as(&lit, Lit::Above).is_empty());
    assert!(lit_as(&lit, Lit::Below).is_empty());
}

#[test]
fn folds_land_in_the_nearest_octave() {
    assert_eq!(lit_as(&lit(down(&[93]), 4), Lit::Above), [21]);
    assert_eq!(lit_as(&lit(down(&[96]), 4), Lit::Above), [24]);
    assert_eq!(lit_as(&lit(down(&[45]), 4), Lit::Below), [9]);
    assert_eq!(lit_as(&lit(down(&[48]), 4), Lit::Below), [0]);
    let both = lit(down(&[93, 45]), 4);
    assert_eq!(lit_as(&both, Lit::Above), [21]);
    assert_eq!(lit_as(&both, Lit::Below), [9]);
}

#[test]
fn a_note_in_the_strip_wins_over_a_folded_one() {
    let lit = lit(down(&[81, 93]), 4);
    assert_eq!(lit[21], Lit::Pressed);
}

#[test]
fn every_held_note_lights_past_the_list() {
    let pressed = Pressed::new(1);
    for note in 60..80 {
        pressed.note(
            0,
            Event::NoteOn {
                instrument: 0,
                note,
                velocity: 100,
                root: None,
            },
        );
    }
    assert_eq!(pressed.held(0).len, crate::input::keyboard::HELD);
    let lit = lit(pressed.down(0), 4);
    assert_eq!(lit_as(&lit, Lit::Pressed), (0..20).collect::<Vec<_>>());
    assert_eq!(pressed.down(1), 0);
}

#[test]
fn the_strip_spans_its_octaves_bounds() {
    assert_eq!(lit_as(&lit(down(&[0, 24]), -1), Lit::Pressed), [0, 24]);
    assert_eq!(lit_as(&lit(down(&[96, 120]), 7), Lit::Pressed), [0, 24]);
    // MIDI's top note folds to its key in the strip's top octave
    assert_eq!(lit_as(&lit(down(&[127]), 7), Lit::Above), [19]);
}

#[test]
fn the_rows_draw_white_and_black_keys_on_the_background() {
    let look = look();
    let c = &look.color;
    let rows = rows(0, 4, &look);
    for row in &rows {
        let cells = cells(row);
        assert_eq!(cells.len(), KEYS);
        assert!(cells
            .iter()
            .all(|(_, style)| style.bg == Some(c.key_background)));
    }
    for row in &rows[..2] {
        let cells = cells(row);
        assert_eq!(cells[0], ("█".to_string(), cells[0].1));
        assert_eq!(cells[0].1.fg, Some(c.key_white));
        assert_eq!(cells[1].1.fg, Some(c.key_black));
        assert_eq!(cells[1].0, "█");
    }
    let lower = cells(&rows[2]);
    assert_eq!(lower[0].0, "█");
    assert_eq!(lower[0].1.fg, Some(c.key_white));
    assert_eq!(lower[1].0, " ");
}

#[test]
fn a_lit_column_takes_its_color_in_every_row() {
    let look = look();
    let c = &look.color;
    let rows = rows(down(&[60, 93]), 4, &look);
    for row in &rows {
        let cells = cells(row);
        assert_eq!(cells[0].1.fg, Some(c.key_pressed));
        assert_eq!(cells[21].1.fg, Some(c.key_above));
    }
}

#[test]
fn the_octave_keys_move_a_strip_within_midi() {
    assert_eq!(shifted(4, 0), 4);
    assert_eq!(shifted(4, 2), 6);
    assert_eq!(shifted(4, -3), 1);
    assert_eq!(shifted(4, 5), 7);
    assert_eq!(shifted(0, -4), -1);
}
