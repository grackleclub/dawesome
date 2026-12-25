//! How a small node divides its inside between its monitors.

use super::small::Slot;
use super::*;

const STACKED: [Monitor; 4] = [
    Monitor::Oscilloscope,
    Monitor::Spectrum,
    Monitor::PeakHistory,
    Monitor::Tuner,
];

/// The inside of a small node showing every monitor.
fn inner() -> Rect {
    inside(asked("", &[], &EVERY))
}

/// Each of `stack`'s names over its graph.
fn named_over_graph(stack: &[Slot]) -> bool {
    stack.iter().all(|slot| {
        let under = slot.graph.y == slot.title.bottom() && slot.graph.x == slot.title.x;
        under && slot.title.height == 1
    })
}

#[test]
fn the_peaks_name_sits_over_a_bar_down_the_left() {
    let inner = inner();
    let small = small(inner, &EVERY);
    let peak = small.peak.unwrap();
    assert_eq!(peak.monitor, Monitor::Peak);
    assert_eq!((peak.title.x, peak.title.y), (inner.x, inner.y));
    assert_eq!(usize::from(peak.title.width), word(Monitor::Peak).0.len());
    // the bar: every row under the name, as wide as it
    assert_eq!(peak.graph.y, peak.title.bottom());
    assert_eq!(peak.graph.bottom(), inner.bottom());
    assert_eq!(
        (peak.graph.x, peak.graph.width),
        (peak.title.x, peak.title.width)
    );
}

#[test]
fn a_rule_parts_the_peak_from_the_stack() {
    let inner = inner();
    let small = small(inner, &EVERY);
    let peak = small.peak.unwrap();
    assert_eq!(small.rule.x, peak.title.right());
    assert_eq!(small.rule.width, 1);
    assert_eq!((small.rule.y, small.rule.height), (inner.y, inner.height));
    // the peak and its rule take what `width` gave them
    assert_eq!(usize::from(small.rule.right() - inner.x), PEAK_SMALL);
    // a space, then the stack, the peak's name level with its first
    let first = small.stack[0];
    assert_eq!(first.title.x, small.rule.right() + 1);
    assert_eq!(first.title.y, peak.title.y);
}

#[test]
fn the_stack_runs_down_in_the_order_given_each_its_own_rows() {
    let inner = inner();
    for order in [STACKED, [STACKED[3], STACKED[1], STACKED[0], STACKED[2]]] {
        let small = small(inner, &order);
        let listed: Vec<_> = small.stack.iter().map(|slot| slot.monitor).collect();
        assert_eq!(listed, order);
        assert_eq!(small.stack[0].title.y, inner.y);
        for pair in small.stack.windows(2) {
            let (over, under) = (pair[0], pair[1]);
            assert_eq!(under.title.x, over.title.x, "{pair:?}");
            assert_eq!(under.title.y, over.title.y + word(over.monitor).1);
            assert_eq!(under.title.y, over.graph.bottom(), "{pair:?}");
        }
        assert!(named_over_graph(&small.stack));
        for slot in &small.stack {
            let (name, _) = word(slot.monitor);
            assert_eq!(usize::from(slot.title.width), name.len());
            assert_eq!(slot.graph.width, small.rows.width);
        }
    }
}

#[test]
fn only_the_monitors_shown_have_a_place() {
    let inner = inner();
    let lone = small(inner, &[Monitor::Oscilloscope]);
    assert_eq!(lone.peak, None);
    assert_eq!(lone.rule, Rect::default());
    assert_eq!(lone.stack.len(), 1);

    let peak = small(inner, &[Monitor::Peak]);
    assert!(peak.peak.is_some());
    assert!(peak.stack.is_empty());

    let none = small(inner, &[]);
    assert_eq!((none.peak, none.rule), (None, Rect::default()));
    assert!(none.stack.is_empty());
}

#[test]
fn without_a_peak_the_stack_starts_a_space_inside_the_border() {
    let inner = inner();
    let beside = small(inner, &EVERY).stack[0];
    let lone = small(inner, &STACKED).stack[0];
    assert_eq!(lone.title.x, inner.x + 1);
    assert!(lone.title.x < beside.title.x);
    assert_eq!(lone.title.y, beside.title.y);
}

#[test]
fn the_body_has_a_space_inside_each_border_and_every_row() {
    let inner = inner();
    let small = small(inner, &[]);
    assert_eq!(small.rows.x, inner.x + 1);
    assert_eq!(small.rows.right(), inner.right() - 1);
    assert_eq!((small.rows.y, small.rows.height), (inner.y, inner.height));
}

#[test]
fn a_stack_too_short_cuts_the_last_monitor_and_drops_the_rest() {
    let inner = inner();
    let rows = |monitor: Monitor| word(monitor).1;
    // the first whole, and one row of the second: its name
    let short = Rect {
        height: rows(STACKED[0]) + 1,
        ..inner
    };
    let small = small(short, &STACKED);
    let listed: Vec<_> = small.stack.iter().map(|slot| slot.monitor).collect();
    assert_eq!(listed, STACKED[..2]);
    assert_eq!(small.stack[0].graph.height, rows(STACKED[0]) - 1);
    assert_eq!(small.stack[1].title.y, short.bottom() - 1);
    assert_eq!(small.stack[1].graph.height, 0);

    // exactly the first: the second has no row
    let exact = Rect {
        height: rows(STACKED[0]),
        ..inner
    };
    assert_eq!(super::small::small(exact, &STACKED).stack.len(), 1);
}

#[test]
fn a_stack_too_narrow_cuts_each_name() {
    let inner = inner();
    let narrow = Rect { width: 6, ..inner };
    let small = small(narrow, &STACKED);
    for slot in &small.stack {
        assert_eq!(slot.title.width, small.rows.width, "{slot:?}");
        assert!(usize::from(slot.title.width) < word(slot.monitor).0.len());
    }
    assert!(!small.stack.is_empty());
}

#[test]
fn every_size_keeps_every_part_inside() {
    for wide in 0..32 {
        for tall in 0..16 {
            let inner = Rect::new(3, 2, wide, tall);
            for shown in [&EVERY[..], &STACKED[..], &EVERY[..1], &[]] {
                let small = small(inner, shown);
                let slots = small.peak.iter().chain(&small.stack);
                let parts = slots.flat_map(|slot| [slot.title, slot.graph]);
                for part in parts.chain([small.rule, small.rows]) {
                    assert!(within(part, inner), "{part:?} in {inner:?}");
                }
                assert!(named_over_graph(&small.stack), "{inner:?}");
            }
        }
    }
}
