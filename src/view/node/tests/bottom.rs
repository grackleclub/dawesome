//! What the bottom border holds: which form of the words fits, where they
//! go, the tray between them, and the overflow note at the right end.

use super::border::{fit, note, Fit, Form, Slot, DASH, LOOSE, TIGHT};
use super::*;

const AREA: Rect = Rect::new(3, 2, 40, 3);
const ENDS: usize = 2 * LOOSE as usize;

fn sizes(left: bool, right: bool) -> Sizes {
    words(left, right).sizes()
}

fn full(word: [&str; 2]) -> usize {
    word[Form::Full as usize].len()
}

fn short(word: [&str; 2]) -> usize {
    word[Form::Short as usize].len()
}

fn at(wide: usize) -> Rect {
    Rect {
        width: wide as u16,
        ..AREA
    }
}

/// Every monitor's key, as a tray.
fn every() -> Vec<(Monitor, char)> {
    tray(&EVERY, &KEYS)
}

fn bare(form: Form) -> Option<Fit> {
    Some(Fit {
        form,
        margin: LOOSE,
        tray: false,
    })
}

fn trayed(form: Form, margin: u16) -> Option<Fit> {
    Some(Fit {
        form,
        margin,
        tray: true,
    })
}

#[test]
fn a_word_alone_is_full_then_short_then_left_off() {
    for (sizes, word) in [(sizes(true, false), LEFT), (sizes(false, true), RIGHT)] {
        // a corner and a cell of border either side
        assert_eq!(fit(full(word) + ENDS, sizes, 0), bare(Form::Full));
        assert_eq!(fit(full(word) + ENDS - 1, sizes, 0), bare(Form::Short));
        assert_eq!(fit(short(word) + ENDS, sizes, 0), bare(Form::Short));
        assert_eq!(fit(short(word) + ENDS - 1, sizes, 0), None);
    }
}

#[test]
fn two_words_are_both_full_then_both_short_then_left_off() {
    let sizes = sizes(true, true);
    // a cell of border between them too
    let whole = full(LEFT) + full(RIGHT) + ENDS + DASH;
    let least = short(LEFT) + short(RIGHT) + ENDS + DASH;
    assert_eq!(fit(whole, sizes, 0), bare(Form::Full));
    assert_eq!(fit(whole - 1, sizes, 0), bare(Form::Short));
    assert_eq!(fit(least, sizes, 0), bare(Form::Short));
    assert_eq!(fit(least - 1, sizes, 0), None);
}

#[test]
fn no_words_and_no_tray_is_no_fit() {
    assert_eq!(fit(usize::from(AREA.width), Sizes::default(), 0), None);
}

#[test]
fn a_tray_goes_between_full_words_then_short_then_tight_to_the_corners() {
    let sizes = sizes(true, true);
    let keys = every().len();
    let whole = full(LEFT) + keys + full(RIGHT) + ENDS;
    let least = short(LEFT) + keys + short(RIGHT);
    assert_eq!(fit(whole, sizes, keys), trayed(Form::Full, LOOSE));
    assert_eq!(fit(whole - 1, sizes, keys), trayed(Form::Short, LOOSE));
    assert_eq!(fit(least + ENDS, sizes, keys), trayed(Form::Short, LOOSE));
    assert_eq!(
        fit(least + ENDS - 1, sizes, keys),
        trayed(Form::Short, TIGHT)
    );
    let tightest = least + 2 * usize::from(TIGHT);
    assert_eq!(fit(tightest, sizes, keys), trayed(Form::Short, TIGHT));
    // left off, and the words stay
    assert_eq!(fit(tightest - 1, sizes, keys), bare(Form::Short));
}

#[test]
fn a_tapped_nodes_least_width_trays_every_monitors_key() {
    let keys = every().len();
    assert_eq!(keys, Monitor::COUNT);
    let fits = |room| fit(room, sizes(true, true), keys).is_some_and(|fit| fit.tray);
    assert!(fits(TRAY));
    assert!(!fits(TRAY - 1));
}

#[test]
fn short_words_with_the_tray_come_before_full_words_without_it() {
    let sizes = sizes(true, true);
    let room = full(LEFT) + full(RIGHT) + ENDS + DASH;
    assert_eq!(fit(room, sizes, 0), bare(Form::Full));
    assert_eq!(fit(room, sizes, 2), trayed(Form::Short, LOOSE));
}

#[test]
fn a_tray_takes_a_space_where_a_word_is_missing() {
    let keys = 2;
    let ends = 2 * usize::from(TIGHT);
    for (sizes, word, spaces) in [
        (sizes(false, true), short(RIGHT), 1),
        (sizes(true, false), short(LEFT), 1),
        (Sizes::default(), 0, 2),
    ] {
        let least = word + keys + spaces + ends;
        assert_eq!(fit(least, sizes, keys), trayed(Form::Short, TIGHT));
        assert!(!fit(least - 1, sizes, keys).is_some_and(|fit| fit.tray));
    }
}

#[test]
fn a_tray_lists_the_hidden_monitors_that_have_a_letter_key_in_order() {
    let all: Vec<_> = EVERY.iter().map(|&m| (m, KEYS[m as usize])).collect();
    let chars: Vec<_> = every()
        .iter()
        .map(|&(m, key)| (m, Some(Key::Char(key))))
        .collect();
    assert_eq!(chars, all);
    // not the order titles index by
    let hidden = [Monitor::Tuner, Monitor::Oscilloscope];
    let listed: Vec<_> = tray(&hidden, &KEYS).iter().map(|&(m, _)| m).collect();
    assert_eq!(listed, hidden);

    let mut keys = KEYS;
    keys[Monitor::PeakHistory as usize] = None;
    keys[Monitor::Spectrum as usize] = Some(Key::Esc);
    let listed: Vec<_> = tray(&EVERY, &keys).iter().map(|&(m, _)| m).collect();
    assert_eq!(
        listed,
        [Monitor::Peak, Monitor::Oscilloscope, Monitor::Tuner]
    );
    assert!(tray(&[], &KEYS).is_empty());
}

#[test]
fn a_note_ends_the_border_a_corner_and_a_dash_in_or_is_left_off() {
    let chars = "+1 more".len();
    // a space either side of it
    let wide = chars + 2;
    let placed = note(at(wide + ENDS), chars);
    assert_eq!(usize::from(placed.width), wide);
    assert_eq!(placed.right(), at(wide + ENDS).right() - LOOSE);
    assert_eq!(placed.x, AREA.x + LOOSE);
    assert_eq!((placed.y, placed.height), (AREA.bottom() - 1, 1));
    // with room to spare it stays at the right end
    assert_eq!(note(AREA, chars).right(), AREA.right() - LOOSE);
    // too narrow: left off, never cut
    assert_eq!(note(at(wide + ENDS - 1), chars), Rect::default());
    assert_eq!(note(AREA, 0), Rect::default());
    // one row is the top border
    assert_eq!(note(Rect { height: 1, ..AREA }, chars), Rect::default());
}

#[test]
fn a_word_alone_sits_a_corner_and_a_dash_from_its_end() {
    let y = AREA.bottom() - 1;
    let right = border(AREA, Some(sizes(false, true)), &[], 0);
    assert_eq!(right.form, Some(Form::Full));
    let wide = full(RIGHT) as u16;
    assert_eq!(
        right.right,
        Rect::new(AREA.right() - LOOSE - wide, y, wide, 1)
    );
    assert_eq!(right.left, Rect::default());

    let left = border(AREA, Some(sizes(true, false)), &[], 0);
    let wide = full(LEFT) as u16;
    assert_eq!(left.left, Rect::new(AREA.x + LOOSE, y, wide, 1));
    assert_eq!(left.right, Rect::default());
    for border in [left, right] {
        assert_eq!((border.tray, border.keys), (Rect::default(), vec![]));
        assert_eq!(border.note, Rect::default());
    }
}

#[test]
fn words_are_as_wide_as_the_form_that_fits() {
    let sizes = sizes(true, true);
    for (wide, form) in [(AREA.width, Form::Full), (TRAY as u16, Form::Short)] {
        let area = Rect {
            width: wide,
            ..AREA
        };
        let border = border(area, Some(sizes), &[], 0);
        assert_eq!(border.form, Some(form), "{wide}");
        let (left, right) = (LEFT[form as usize], RIGHT[form as usize]);
        assert_eq!(usize::from(border.left.width), left.len(), "{wide}");
        assert_eq!(usize::from(border.right.width), right.len(), "{wide}");
        assert_eq!(border.left.x, area.x + LOOSE, "{wide}");
        assert_eq!(border.right.right(), area.right() - LOOSE, "{wide}");
        assert!(border.left.right() < border.right.x, "{wide}");
    }
}

#[test]
fn words_that_cannot_fit_are_left_off() {
    let least = short(RIGHT) + ENDS;
    let border = border(at(least - 1), Some(sizes(false, true)), &[], 0);
    assert_eq!(border, Border::default());
}

#[test]
fn a_border_without_words_has_no_tray_but_keeps_its_note() {
    let chars = 7;
    let border = border(AREA, None, &every(), chars);
    assert_eq!(border.note, note(AREA, chars));
    assert!(!border.note.is_empty());
    assert_eq!(
        border,
        Border {
            note: border.note,
            ..Border::default()
        }
    );
}

#[test]
fn one_row_has_no_bottom_border_to_hold_anything() {
    let area = Rect { height: 1, ..AREA };
    let border = border(area, Some(sizes(true, true)), &every(), 7);
    assert_eq!(border, Border::default());
}

#[test]
fn a_note_takes_its_room_from_the_words_and_sits_a_dash_past_them() {
    let chars = 7;
    let sizes = sizes(true, true);
    let whole = full(LEFT) + full(RIGHT) + ENDS + DASH;
    let taken = chars + 2 + DASH;
    let roomy = border(at(whole + taken), Some(sizes), &[], chars);
    assert_eq!(roomy.form, Some(Form::Full));
    assert_eq!(
        usize::from(roomy.right.right()) + DASH,
        usize::from(roomy.note.x)
    );
    assert_eq!(roomy.left.x, AREA.x + LOOSE);
    // a cell less and the words shorten, though alone they would fit
    let area = at(whole + taken - 1);
    let tight = border(area, Some(sizes), &[], chars);
    assert_eq!(tight.form, Some(Form::Short));
    assert_eq!(tight.note, note(area, chars));
    assert_eq!(
        usize::from(tight.right.right()) + DASH,
        usize::from(tight.note.x)
    );
    assert_eq!(border(area, Some(sizes), &[], 0).form, Some(Form::Full));
}

/// Asserts `border`'s keys are `tray`, each on its own cell of the bottom
/// border, side by side in that order. Returns the first cell and the last.
fn packed(border: &Border, area: Rect, tray: &[(Monitor, char)]) -> (Rect, Rect) {
    let y = area.bottom() - 1;
    let first = border.keys[0].at;
    let cells = (first.x..).map(|x| Rect::new(x, y, 1, 1));
    let slots = tray
        .iter()
        .zip(cells)
        .map(|(&(monitor, key), at)| Slot { monitor, key, at });
    assert_eq!(border.keys, slots.collect::<Vec<_>>());
    (first, border.keys[tray.len() - 1].at)
}

#[test]
fn the_tray_packs_every_key_between_the_words() {
    let tray = every();
    let sizes = sizes(true, true);
    for (wide, form) in [
        (TRAY, Form::Short),
        (TRAY + 7, Form::Short),
        (40, Form::Full),
    ] {
        let area = at(wide);
        let border = border(area, Some(sizes), &tray, 0);
        assert_eq!(border.form, Some(form), "{wide}");
        let (first, last) = packed(&border, area, &tray);
        // a word's own spaces keep the keys clear of its letters
        assert_eq!(border.left.right(), first.x, "{wide}");
        assert_eq!(border.tray.x, first.x, "{wide}");
        assert!(last.right() <= border.right.x, "{wide}");
        assert!(within(border.tray, area), "{wide}");
    }
}

#[test]
fn at_its_least_the_tray_touches_both_words_tight_against_the_corners() {
    let tray = every();
    let area = at(TRAY);
    let border = border(area, Some(sizes(true, true)), &tray, 0);
    let (first, last) = packed(&border, area, &tray);
    assert_eq!(border.left.x, area.x + TIGHT);
    assert_eq!(border.right.right(), area.right() - TIGHT);
    assert_eq!(border.tray, first.union(last));
    assert_eq!(border.tray.right(), border.right.x);
}

#[test]
fn a_tray_short_of_the_right_word_ends_in_a_space() {
    let tray = every();
    let area = at(TRAY + 7);
    let border = border(area, Some(sizes(true, true)), &tray, 0);
    let (_, last) = packed(&border, area, &tray);
    assert_eq!(border.tray.right(), last.right() + 1);
    assert!(border.tray.right() <= border.right.x);
}

#[test]
fn a_tray_with_no_left_word_starts_with_a_space() {
    let tray = every();
    for wide in [TRAY, TRAY + 7] {
        let area = at(wide);
        let border = border(area, Some(sizes(false, true)), &tray, 0);
        let (first, last) = packed(&border, area, &tray);
        assert_eq!(border.left, Rect::default(), "{wide}");
        assert_eq!(border.tray.x + 1, first.x, "{wide}");
        assert!(border.tray.x > area.x, "{wide}");
        assert!(last.right() <= border.right.x, "{wide}");
        assert!(border.tray.right() <= border.right.x, "{wide}");
    }
}

#[test]
fn a_tray_with_no_right_word_ends_in_a_space_inside_the_corner() {
    let tray = every();
    let area = at(TRAY);
    let border = border(area, Some(sizes(true, false)), &tray, 0);
    let (_, last) = packed(&border, area, &tray);
    assert_eq!(border.right, Rect::default());
    assert_eq!(border.tray.right(), last.right() + 1);
    assert!(border.tray.right() < area.right());
}

#[test]
fn a_tray_that_cannot_fit_is_left_off_and_the_words_stay() {
    let area = at(TRAY - 1);
    let border = border(area, Some(sizes(true, true)), &every(), 0);
    assert_eq!(border.form, Some(Form::Short));
    assert_eq!((border.tray, &border.keys[..]), (Rect::default(), &[][..]));
    assert_eq!(border.left.x, area.x + LOOSE);
    assert_eq!(border.right.right(), area.right() - LOOSE);
}
