//! How a large node divides its inside: a titled box each.

use super::large::{Boxed, HISTORY, PEAK, TUNER};
use super::*;

const INNER: Rect = Rect::new(4, 3, 62, 21);
const HALF: u16 = 50;

fn boxes(monitors: &[Monitor]) -> Vec<Boxed> {
    large(INNER, monitors, HALF)
}

/// `monitor`'s box among `boxes`.
fn area(boxes: &[Boxed], monitor: Monitor) -> Rect {
    boxes.iter().find(|b| b.monitor == monitor).unwrap().area
}

/// Whether `column` fills `whole`, each box under the last.
fn tiles(column: &[Rect], whole: Rect) -> bool {
    let across = column
        .iter()
        .all(|at| (at.x, at.width) == (whole.x, whole.width));
    let down = column.windows(2).all(|pair| pair[1].y == pair[0].bottom());
    let ends = column[0].y == whole.y && column[column.len() - 1].bottom() == whole.bottom();
    across && down && ends
}

#[test]
fn every_monitor_shown_has_one_box_in_a_fixed_order() {
    let shown = [Monitor::Tuner, Monitor::Spectrum, Monitor::Peak];
    let listed: Vec<_> = boxes(&shown).iter().map(|b| b.monitor).collect();
    assert_eq!(listed, [Monitor::Peak, Monitor::Spectrum, Monitor::Tuner]);
    let listed: Vec<_> = boxes(&EVERY).iter().map(|b| b.monitor).collect();
    assert_eq!(listed, EVERY);
    assert!(boxes(&[]).is_empty());
}

#[test]
fn the_peak_is_a_narrow_box_down_the_left() {
    let boxes = boxes(&EVERY);
    let peak = area(&boxes, Monitor::Peak);
    assert_eq!(
        peak,
        Rect {
            width: PEAK,
            ..INNER
        }
    );
    for boxed in &boxes[1..] {
        assert_eq!(boxed.area.x, peak.right(), "{boxed:?}");
        assert_eq!(boxed.area.right(), INNER.right(), "{boxed:?}");
    }
}

#[test]
fn the_rest_stack_scope_spectrum_history_tuner_the_last_two_short() {
    let boxes = boxes(&EVERY);
    let rest = Rect {
        x: INNER.x + PEAK,
        width: INNER.width - PEAK,
        ..INNER
    };
    let column: Vec<_> = EVERY[1..].iter().map(|&m| area(&boxes, m)).collect();
    assert!(tiles(&column, rest), "{column:?}");
    assert_eq!(area(&boxes, Monitor::PeakHistory).height, HISTORY);
    assert_eq!(area(&boxes, Monitor::Tuner).height, TUNER);
    // the graphs halve what the short boxes leave
    let (scope, spectrum) = (column[0].height, column[1].height);
    assert_eq!(scope + spectrum, rest.height - HISTORY - TUNER);
    assert!(scope.abs_diff(spectrum) <= 1);
}

#[test]
fn the_spectrum_takes_its_percent_of_the_graphs() {
    let shown = [Monitor::Oscilloscope, Monitor::Spectrum];
    let tall = |percent: u16| area(&large(INNER, &shown, percent), Monitor::Spectrum).height;
    assert_eq!(tall(0), 0);
    assert_eq!(tall(100), INNER.height);
    // past all of it is all of it
    assert_eq!(tall(250), INNER.height);
    assert!(tall(25) < tall(HALF) && tall(HALF) < tall(75));
    for percent in [0, 25, HALF, 75, 100] {
        let boxes = large(INNER, &shown, percent);
        let scope = area(&boxes, Monitor::Oscilloscope).height;
        assert_eq!(scope + tall(percent), INNER.height, "{percent}");
    }
}

#[test]
fn a_graph_alone_takes_the_others_share() {
    for (monitor, percent) in [
        (Monitor::Oscilloscope, 100),
        (Monitor::Oscilloscope, 0),
        (Monitor::Spectrum, 0),
        (Monitor::Spectrum, 100),
    ] {
        let boxes = large(INNER, &[monitor, Monitor::Tuner], percent);
        let column = [area(&boxes, monitor), area(&boxes, Monitor::Tuner)];
        assert!(tiles(&column, INNER), "{monitor:?} {percent}");
        assert_eq!(column[1].height, TUNER, "{monitor:?} {percent}");
    }
}

#[test]
fn a_monitor_alone_fills_the_node() {
    for monitor in EVERY {
        let boxes = boxes(&[monitor]);
        let whole = match monitor {
            Monitor::Peak => Rect {
                width: PEAK,
                ..INNER
            },
            _ => INNER,
        };
        assert_eq!(boxes.len(), 1, "{monitor:?}");
        assert_eq!(boxes[0].area, whole, "{monitor:?}");
    }
}

#[test]
fn what_is_left_fills_the_place_of_a_monitor_not_shown() {
    let rest = Rect {
        x: INNER.x + PEAK,
        width: INNER.width - PEAK,
        ..INNER
    };
    let filled = boxes(&[Monitor::Peak, Monitor::Spectrum]);
    assert_eq!(area(&filled, Monitor::Spectrum), rest);

    // the history is short only under a graph, the tuner only under
    // anything
    let under = boxes(&[Monitor::Oscilloscope, Monitor::PeakHistory]);
    let column = [Monitor::Oscilloscope, Monitor::PeakHistory].map(|m| area(&under, m));
    assert!(tiles(&column, INNER));
    assert_eq!(column[1].height, HISTORY);

    let pair = boxes(&[Monitor::PeakHistory, Monitor::Tuner]);
    let column = [Monitor::PeakHistory, Monitor::Tuner].map(|m| area(&pair, m));
    assert!(tiles(&column, INNER));
    assert_eq!(column[1].height, TUNER);
    assert!(column[0].height > HISTORY);
}

#[test]
fn a_box_is_titled_one_cell_in_on_its_top_border() {
    for boxed in boxes(&EVERY) {
        let (name, _) = word(boxed.monitor);
        // a space either side of the name
        let wide = name.len() as u16 + 2;
        let at = Rect::new(boxed.area.x + 1, boxed.area.y, wide, 1);
        assert_eq!(boxed.title, at, "{boxed:?}");
    }
}

#[test]
fn a_title_is_cut_between_its_boxs_corners_and_left_off_a_box_too_small() {
    let shown = [Monitor::PeakHistory];
    let titled = |inner: Rect| large(inner, &shown, HALF)[0].title;
    let narrow = Rect { width: 9, ..INNER };
    assert_eq!(
        titled(narrow),
        Rect::new(narrow.x + 1, narrow.y, narrow.width - 2, 1)
    );
    for wide in 0..=2 {
        let corners = Rect {
            width: wide,
            ..INNER
        };
        assert_eq!(titled(corners), Rect::default(), "{wide}");
    }
    assert_eq!(titled(Rect { height: 0, ..INNER }), Rect::default());
    // a share of none leaves the spectrum no box to title
    let shown = [Monitor::Oscilloscope, Monitor::Spectrum];
    let none = large(INNER, &shown, 0);
    assert_eq!(none[1].title, Rect::default());
}

#[test]
fn every_size_keeps_every_box_inside_and_apart() {
    for wide in 0..40 {
        for tall in 0..24 {
            let inner = Rect::new(3, 2, wide, tall);
            let boxes = large(inner, &EVERY, HALF);
            for (i, boxed) in boxes.iter().enumerate() {
                assert!(within(boxed.area, inner), "{boxed:?} in {inner:?}");
                assert!(within(boxed.title, boxed.area), "{boxed:?}");
                let others = boxes[..i].iter().filter(|other| !other.area.is_empty());
                for other in others.filter(|_| !boxed.area.is_empty()) {
                    assert!(!boxed.area.intersects(other.area), "{inner:?}");
                }
            }
        }
    }
}
