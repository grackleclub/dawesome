//! The size a small node asks for holds what it shows, and no more.

use super::*;

/// Sets of monitors with a peak and without, alone and stacked.
const SETS: [&[Monitor]; 7] = [
    &EVERY,
    &[Monitor::Oscilloscope],
    &[Monitor::PeakHistory],
    &[Monitor::Peak],
    &[Monitor::Peak, Monitor::Oscilloscope],
    &[Monitor::Oscilloscope, Monitor::Tuner],
    &[Monitor::Peak, Monitor::Tuner],
];

/// The inside of a node of the size it asks for, divided.
fn divided(title: &str, body: &[Row], monitors: &[Monitor]) -> (Rect, small::Small) {
    let inner = inside(asked(title, body, monitors));
    (inner, small(inner, monitors))
}

#[test]
fn a_body_wider_than_the_title_sets_the_width_and_fits_exactly() {
    let body = [Row::pair("gate", "release"), Row::line("minilogue")];
    let widest = body.iter().map(Row::width).max().unwrap();
    assert!(widest > TITLE.len());
    let (inner, small) = divided(TITLE, &body, &[]);
    assert_eq!(usize::from(small.rows.width), widest);
    assert_eq!(usize::from(small.rows.height), body.len());
    assert!(within(small.rows, inner));
}

#[test]
fn a_title_wider_than_the_body_sets_the_width() {
    let body = [Row::line("1 in")];
    let bare = width(0, &[], &[]);
    // a space either side of it
    let pads = 2;
    assert!(body[0].width() < TITLE.len() + pads);
    assert_eq!(width(TITLE.len(), &body, &[]), bare + TITLE.len() + pads);
    let area = asked(TITLE, &body, &[]);
    assert!(usize::from(title(area, TITLE, usize::MAX).at.width) >= TITLE.len() + pads);
    // bare, a node is all border and margin
    assert_eq!(divided("", &[], &[]).1.rows.width, 0);
}

#[test]
fn an_empty_node_still_has_a_row_and_each_body_row_adds_one() {
    let body = [Row::line("a"), Row::line("b"), Row::line("c")];
    assert_eq!(height(&[], &[]), height(&body[..1], &[]));
    for rows in 1..body.len() {
        let taller = height(&body[..=rows], &[]);
        assert_eq!(taller, height(&body[..rows], &[]) + 1, "{rows}");
    }
    let (_, small) = divided(TITLE, &[], &[]);
    assert_eq!(small.rows.height, 1);
}

#[test]
fn every_monitor_shown_has_its_name_whole_and_all_its_rows() {
    for shown in SETS {
        let (inner, small) = divided("", &[], shown);
        let slots: Vec<_> = small.peak.iter().chain(&small.stack).collect();
        assert_eq!(slots.len(), shown.len(), "{shown:?}");
        for slot in slots {
            let (name, rows) = word(slot.monitor);
            assert_eq!(usize::from(slot.title.width), name.len(), "{shown:?}");
            assert!(within(slot.title, inner), "{shown:?}");
            assert!(within(slot.graph, inner), "{shown:?}");
            match slot.monitor {
                // a row of bar at least
                Monitor::Peak => assert!(slot.graph.height >= 1, "{shown:?}"),
                _ => assert_eq!(slot.graph.height, rows - 1, "{shown:?}"),
            }
        }
    }
}

#[test]
fn a_stack_is_exactly_as_tall_and_as_wide_as_the_node_asks() {
    for shown in SETS {
        let Some(last) = shown.iter().rfind(|&&m| m != Monitor::Peak) else {
            continue;
        };
        let (inner, small) = divided("", &[], shown);
        let slot = small.stack.last().unwrap();
        assert_eq!(slot.monitor, *last, "{shown:?}");
        assert_eq!(usize::from(slot.graph.width), STACK, "{shown:?}");
        assert_eq!(slot.graph.bottom(), inner.bottom(), "{shown:?}");
    }
}

#[test]
fn a_peak_and_a_stack_sit_side_by_side() {
    let bare = width(0, &[], &[]);
    let peak = width(0, &[], &[Monitor::Peak]);
    let stack = width(0, &[], &[Monitor::Oscilloscope]);
    let both = width(0, &[], &[Monitor::Peak, Monitor::Oscilloscope]);
    assert_eq!(peak - bare, PEAK_SMALL);
    assert_eq!(stack - bare, STACK);
    assert_eq!(both - bare, PEAK_SMALL + STACK);
}

#[test]
fn a_monitor_more_never_makes_the_node_smaller() {
    for shown in SETS {
        for less in 0..shown.len() {
            let fewer = &shown[..less];
            assert!(width(0, &[], fewer) <= width(0, &[], shown), "{shown:?}");
            assert!(height(&[], fewer) <= height(&[], shown), "{shown:?}");
        }
    }
    // each stacked monitor adds its rows
    let one = height(&[], &[Monitor::Oscilloscope]);
    let two = height(&[], &[Monitor::Oscilloscope, Monitor::Tuner]);
    assert_eq!(two, one + word(Monitor::Tuner).1);
}

#[test]
fn monitors_take_the_place_of_the_body() {
    let body = vec![Row::line("held"); 9];
    let shown = [Monitor::Oscilloscope];
    assert_eq!(height(&body, &shown), height(&[], &shown));
    assert!(height(&body, &shown) < height(&body, &[]));
}
