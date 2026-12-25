//! The characters the graph draws, one snapshot per shape. Colors are in
//! `color`.

use super::*;

/// Enough of a tap to show its box without filling the snapshot.
const SHOWN: [Monitor; 2] = [Monitor::Peak, Monitor::Oscilloscope];

/// `case` drawn in `width` by `height`, a line per row, trailing blanks
/// dropped.
fn text(case: &Case, width: u16, height: u16) -> String {
    let graph = case.graph();
    let laid = graph.laid(Rect::new(0, 0, width, height));
    let (buffer, _) = draw(&graph, &laid);
    let rows = (0..height).map(|y| {
        let row: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
        row.trim_end().to_string()
    });
    rows.collect::<Vec<_>>().join("\n")
}

fn case(source: &str, audio_in: bool) -> Case {
    let mut case = Case::new(source, audio_in);
    case.show(&SHOWN);
    case
}

#[test]
fn two_sources_into_a_filtered_voice() {
    let mut case = case(FILTERED_VOICE, false);
    let keys = case.node(Role::Keyboard);
    case.bodies[keys] = vec![Row::pair("oct", "+0"), Row::pair("last", "c")];
    insta::assert_snapshot!(text(&case, 116, 9));
}

#[test]
fn a_keyboard_forked_to_two_voices() {
    let case = case(TWO_VOICES, false);
    insta::assert_snapshot!(text(&case, 100, 11));
}

#[test]
fn audio_in_muted_under_the_voice() {
    let mut case = case(FILTERED_VOICE, true);
    case.mute(Role::AudioIn);
    insta::assert_snapshot!(text(&case, 124, 14));
}

#[test]
fn labels_cut_to_fit_a_pane_a_little_too_narrow() {
    let mut case = case(FILTERED_VOICE, true);
    case.mute(Role::AudioIn);
    insta::assert_snapshot!(text(&case, 116, 14));
}

#[test]
fn a_graph_clipped_by_a_narrow_short_pane() {
    let mut case = case(FILTERED_VOICE, true);
    case.mute(Role::AudioIn);
    insta::assert_snapshot!(text(&case, 44, 9));
}

#[test]
fn every_small_size_draws_inside_its_area() {
    let mut case = Case::new(MORPH_AND_LEAD, true);
    case.mute(Role::AudioIn);
    let mut graph = case.graph();
    graph.focus = Some(case.node(Role::Instrument(0)));
    for width in 0..64 {
        for height in 0..14 {
            // off the corner, so a write before the area panics too
            let laid = graph.laid(Rect::new(3, 2, width, height));
            draw(&graph, &laid);
        }
    }
}
