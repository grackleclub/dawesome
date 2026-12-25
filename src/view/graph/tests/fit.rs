use super::*;

const STOCK_SCENE: &str = include_str!("../../../../lua/stock/scene/default.lua");

/// The longest label, in chars.
fn longest(case: &Case) -> usize {
    let nodes = 0..case.topology.nodes.len();
    nodes.map(|i| case.chars(i)).max().unwrap()
}

/// How wide `case` is with labels cut to `cap`, and its gaps.
fn placed(case: &Case, tight: bool, cap: usize) -> Layout {
    let graph = case.graph();
    let parts = graph.parts();
    place(&parts, graph.bent(&parts), tight, cap)
}

fn at(width: usize) -> Rect {
    Rect::new(0, 0, u16::try_from(width).unwrap(), WIDE.height)
}

/// Whether every box is as wide as its node.
fn whole(laid: &Laid) -> bool {
    let wides = laid.areas().iter().zip(&laid.wides);
    wides
        .into_iter()
        .all(|(at, &wide)| usize::from(at.width) == wide)
}

#[test]
fn with_room_labels_are_whole_and_a_bend_takes_its_full_gap() {
    let case = Case::new(FILTERED_VOICE, true);
    let laid = case.laid(WIDE);
    assert_eq!(laid.layout.cap, longest(&case));
    // the second source bends into the voice, audio in into the sum
    let gaps = [0, BENT, BENT, STRAIGHT, STRAIGHT];
    assert_eq!(laid.layout.gaps, gaps);
    assert!(whole(&laid));
}

#[test]
fn one_cell_short_the_longest_label_gives_up_one_cell() {
    let case = Case::new(LONG_NAME, false);
    let full = case.laid(WIDE).layout.width;
    let laid = case.laid(at(full - 1));
    assert_eq!(laid.layout.cap, longest(&case) - 1);
    assert_eq!(laid.layout.width, full - 1);
    assert!(whole(&laid));
    // only the longest is cut
    assert!(case.chars(case.node(Role::Keyboard)) <= laid.layout.cap);
}

#[test]
fn labels_cut_to_their_least_before_a_bend_tightens() {
    let case = Case::new(FILTERED_VOICE, true);
    let loose = placed(&case, false, LABEL_MIN);
    let laid = case.laid(at(loose.width));
    assert_eq!(laid.layout.gaps, loose.gaps);
    assert_eq!(laid.layout.width, loose.width);
    assert!(laid.layout.cap < longest(&case));
    assert!(whole(&laid));

    // a cell less: the bends tighten, and labels take back what that frees
    let laid = case.laid(at(loose.width - 1));
    assert_eq!(laid.layout.gaps, [0, TIGHT, TIGHT, STRAIGHT, STRAIGHT]);
    assert!(laid.layout.width < loose.width);
    assert!(laid.layout.cap > LABEL_MIN);
    assert!(whole(&laid));
}

#[test]
fn a_graph_too_wide_at_its_tightest_keeps_its_labels_and_is_clipped() {
    let case = Case::new(FILTERED_VOICE, true);
    let tightest = placed(&case, true, LABEL_MIN);
    let laid = case.laid(at(tightest.width));
    assert_eq!(laid.layout.cap, LABEL_MIN);
    assert!(whole(&laid));

    let laid = case.laid(at(tightest.width - 1));
    assert_eq!(laid.layout.cap, longest(&case));
    assert_eq!(laid.layout.gaps, tightest.gaps);
    assert!(laid.layout.width > tightest.width);
    assert!(!whole(&laid));
}

#[test]
fn the_stock_scene_fits_a_120_column_terminal_unclipped() {
    // less the pane's borders
    const PANE: u16 = 120 - 2;
    for audio_in in [false, true] {
        let case = Case::new(STOCK_SCENE, audio_in);
        let laid = case.laid(Rect::new(0, 0, PANE, WIDE.height));
        assert!(laid.layout.width <= usize::from(PANE), "{audio_in}");
        assert!(whole(&laid), "{audio_in}");
    }
}
