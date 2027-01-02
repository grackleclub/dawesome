use super::*;

const ONE_KEYBOARD: &str = include_str!("../../../../tests/lua/cases/one_voice_one_keyboard.lua");

fn widest(rows: &[Row]) -> usize {
    rows.iter().map(Row::width).max().unwrap()
}

/// The first note `label` gives a label `chars` long.
fn labelled(label: impl Fn(u8) -> Option<usize>, chars: usize) -> u8 {
    (0..=127).find(|&note| label(note) == Some(chars)).unwrap()
}

#[test]
fn the_keyboards_rows_are_as_wide_whatever_is_held() {
    let (_, _, model) = screen_hits(ONE_KEYBOARD, false, |_| {});
    let names = &model.names;
    let keymap = model.keyboard.keymap();
    let look = Look::new(&crate::script::config_defaults().tui);
    let mut glance = model.glance();
    let keys: Vec<char> = crate::view::tui::help::layout(keymap)
        .into_iter()
        .flatten()
        .flatten()
        .collect();
    assert!(!keys.is_empty());
    for degrees in [false, true] {
        let chars = |note: u8| {
            let label = match degrees {
                true => names.degree(note),
                false => names.letter(note),
            };
            label.map(|label| label.chars().count())
        };
        let (natural, accidental) = (labelled(chars, 1), labelled(chars, 2));
        glance.held = holding(&[], 0);
        let silent = widest(&keyboard_rows(&glance, names, keymap, &look, degrees));
        for &key in &keys {
            for note in [natural, accidental] {
                glance.held = holding(&[(key, note)], 1);
                let rows = keyboard_rows(&glance, names, keymap, &look, degrees);
                assert_eq!(widest(&rows), silent, "{key} {note} {degrees}");
            }
        }
    }
}
