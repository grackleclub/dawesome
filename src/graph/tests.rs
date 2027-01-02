use super::*;
use crate::script::load_source;
use crate::spec::Scene;

const DEFAULT_SCENE: &str = include_str!("../../lua/stock/scene/default.lua");

const TWO_VOICES_ONE_KEYBOARD: &str = r"
local a, b = daw.instrument({}), daw.instrument({})
local keys = daw.input.keyboard({})
keys:connect(a)
keys:connect(b)
return daw.scene({ input = { keys } })
";

const MIDI_ONLY: &str = r"
local a = daw.instrument({})
local pads = daw.input.midi({ channel = 10 })
pads:connect(a)
return daw.scene({ input = { pads } })
";

const KEYBOARD_AND_MIDI_INTO_A_SHELF: &str =
    include_str!("../../tests/lua/cases/keyboard_and_midi_into_a_shelf.lua");

const FIVE_NOTES_ONE_KEYBOARD: &str =
    include_str!("../../tests/lua/cases/five_notes_one_keyboard.lua");

fn scene(source: &str) -> Scene {
    load_source(source, "test", 48000).unwrap()
}

fn topology(source: &str, audio_in: bool) -> Topology {
    let scene = scene(source);
    let streams = Streams {
        output: 0,
        input: audio_in.then_some(1),
        pools: (0..scene.reports.len()).map(|i| 2 + i).collect(),
    };
    Topology::new(&scene, audio_in, "test device", &streams)
}

fn scene_with_voices(count: usize) -> String {
    let mut source = String::from("local keys = daw.input.keyboard({})\n");
    for i in 0..count {
        source += &format!("keys:connect(daw.instrument({{}}))--{i}\n");
    }
    source.push_str("return daw.scene({ input = { keys } })\n");
    source
}

#[test]
fn two_sources_on_one_voice_are_one_row_into_the_filter() {
    let loaded = scene(KEYBOARD_AND_MIDI_INTO_A_SHELF);
    let t = topology(KEYBOARD_AND_MIDI_INTO_A_SHELF, false);
    let placed: Vec<_> = t.nodes.iter().map(|n| (n.column, n.role)).collect();
    assert_eq!(
        placed,
        [
            (Column::In, Role::Keyboard),
            (Column::In, Role::Midi),
            (Column::Voice, Role::Instrument(0)),
            (Column::Sum, Role::Sum),
            (Column::Mix, Role::Filter),
            (Column::Out, Role::Output),
        ]
    );
    let at = |role| t.nodes.iter().position(|n| n.role == role).unwrap();
    let label = |role| t.nodes[at(role)].label.as_str();
    assert_eq!(Some(label(Role::Keyboard)), loaded.keymap.name.as_deref());
    assert_eq!(label(Role::Instrument(0)), "bass");
    assert_eq!(label(Role::Output), "test device");
    let kind = loaded.filter_report.as_ref().unwrap().kind;
    assert!(kind.contains('_'), "{kind}");
    assert_eq!(label(Role::Filter), kind.replace('_', " "));

    let grid = Grid::new(&t);
    // a line's number is its voice's, else its source's
    assert_eq!(grid.row(1), Some(at(Role::Instrument(0))));
    assert_eq!(grid.row(2), Some(at(Role::Midi)));
    assert_eq!(grid.row(3), None);
}

#[test]
fn audio_in_is_a_source_wired_to_the_sum() {
    let t = topology(DEFAULT_SCENE, true);
    let role = |role| t.nodes.iter().position(|n| n.role == role).unwrap();
    let (input, sum) = (role(Role::AudioIn), role(Role::Sum));
    assert_eq!(t.nodes[input].column, Column::In);
    let from: Vec<_> = t.edges.iter().filter(|e| e.from == input).collect();
    assert_eq!(from.len(), 1);
    assert_eq!(from[0].to, sum);
    assert_eq!(Grid::new(&t).row(3), Some(input));
}

#[test]
fn a_source_that_feeds_no_voice_sits_below_every_other_and_every_voice() {
    let t = topology(TWO_VOICES_ONE_KEYBOARD, true);
    let grid = Grid::new(&t);
    let input = t
        .nodes
        .iter()
        .position(|n| n.role == Role::AudioIn)
        .unwrap();
    for (other, node) in t.nodes.iter().enumerate() {
        if matches!(node.column, Column::In | Column::Voice) && other != input {
            assert!(grid.line(other) < grid.line(input), "{}", node.label);
        }
    }
}

#[test]
fn steps_follow_an_edge_that_passes_over_a_column() {
    let t = topology(TWO_VOICES_ONE_KEYBOARD, true);
    let grid = Grid::new(&t);
    let role = |role| t.nodes.iter().position(|n| n.role == role).unwrap();
    let (input, sum) = (role(Role::AudioIn), role(Role::Sum));
    assert_eq!(grid.step(input, Dir::Right), Some(sum));
    // the nearer column wins on the way back
    assert_eq!(grid.step(sum, Dir::Left), grid.row(1));
}

#[test]
fn a_keyboard_feeding_two_voices_forks_to_two_rows() {
    let t = topology(TWO_VOICES_ONE_KEYBOARD, false);
    let grid = Grid::new(&t);
    assert!(grid.row(2).is_some());
    assert_eq!(grid.row(3), None);
    let keys = t
        .nodes
        .iter()
        .position(|n| n.role == Role::Keyboard)
        .unwrap();
    assert_eq!(grid.line(keys), 0);
    assert_eq!(t.edges.iter().filter(|e| e.from == keys).count(), 2);
}

#[test]
fn ten_voices_number_only_nine_rows() {
    let grid = Grid::new(&topology(&scene_with_voices(10), false));
    assert!(grid.row(9).is_some());
    assert_eq!(grid.row(10), None);
}

#[test]
fn no_filter_joins_sum_to_out() {
    let t = topology(TWO_VOICES_ONE_KEYBOARD, false);
    assert!(t.nodes.iter().all(|n| n.role != Role::Filter));
    let sum = t.nodes.iter().position(|n| n.role == Role::Sum).unwrap();
    let out = t.nodes.iter().position(|n| n.role == Role::Output).unwrap();
    assert!(t.edges.iter().any(|e| e.from == sum && e.to == out));
}

#[test]
fn steps_follow_edges_and_rows() {
    let t = topology(TWO_VOICES_ONE_KEYBOARD, true);
    let grid = Grid::new(&t);
    let first = grid.row(1).unwrap();
    assert_eq!(grid.step(first, Dir::Down), grid.row(2));
    assert_eq!(
        t.nodes[grid.step(first, Dir::Left).unwrap()].role,
        Role::Keyboard
    );
    assert_eq!(
        t.nodes[grid.step(first, Dir::Right).unwrap()].role,
        Role::Sum
    );
    // past the voices' last line, down goes on to another column's
    let input = t.nodes.iter().position(|n| n.role == Role::AudioIn);
    assert_eq!(grid.step(grid.row(2).unwrap(), Dir::Down), input);
    assert_eq!(grid.step(input.unwrap(), Dir::Down), None);
}

#[test]
fn down_from_a_column_of_one_goes_to_the_next_line() {
    let t = topology(DEFAULT_SCENE, true);
    let grid = Grid::new(&t);
    let role = |role| t.nodes.iter().position(|n| n.role == role).unwrap();
    let (midi, input) = (role(Role::Midi), role(Role::AudioIn));
    for from in [Role::Output, Role::Filter, Role::Sum, Role::Instrument(0)] {
        assert_eq!(grid.step(role(from), Dir::Down), Some(midi), "{from:?}");
    }
    assert_eq!(grid.step(midi, Dir::Down), Some(input));
    // up keeps to the column, so the way back is the way an edge runs
    assert_eq!(grid.step(midi, Dir::Up), Some(role(Role::Keyboard)));
    assert_eq!(grid.step(role(Role::Output), Dir::Up), None);
}

#[test]
fn a_midi_only_scene_has_no_keyboard() {
    let t = topology(MIDI_ONLY, false);
    assert!(t.nodes.iter().all(|n| n.role != Role::Keyboard));
}

#[test]
fn taps_sit_on_audio_in_voices_and_the_output() {
    let t = topology(DEFAULT_SCENE, true);
    let tapped: Vec<_> = t
        .nodes
        .iter()
        .filter(|n| n.stream.is_some())
        .map(|n| n.role)
        .collect();
    assert_eq!(tapped, [Role::AudioIn, Role::Instrument(0), Role::Output]);
    let input = t.nodes.iter().find(|n| n.role == Role::AudioIn).unwrap();
    assert_eq!(input.stream, Some(1));
}

#[test]
fn midi_labels_carry_the_channel() {
    let t = topology(MIDI_ONLY, false);
    assert_eq!(t.nodes[0].label, "midi ch10");
}

#[test]
fn sources_sharing_a_voice_row_stack_on_lines() {
    let t = topology(DEFAULT_SCENE, false);
    let grid = Grid::new(&t);
    let keys = t
        .nodes
        .iter()
        .position(|n| n.role == Role::Keyboard)
        .unwrap();
    let midi = t.nodes.iter().position(|n| n.role == Role::Midi).unwrap();
    assert_ne!(grid.line(keys), grid.line(midi));
    assert_eq!(last_line(&t, &grid), 1);
    assert_eq!(grid.step(keys, Dir::Down), Some(midi));
    assert_eq!(grid.step(midi, Dir::Up), Some(keys));
    let morph = grid.row(1).unwrap();
    assert_eq!(grid.line(morph), grid.line(keys));
}

#[test]
fn a_voice_row_starts_after_the_previous_rows_last_line() {
    let t = topology(TWO_VOICES_ONE_KEYBOARD, false);
    let grid = Grid::new(&t);
    assert_eq!(grid.line(grid.row(1).unwrap()), 0);
    assert_eq!(grid.line(grid.row(2).unwrap()), 1);
    assert_eq!(last_line(&t, &grid), 1);
}

#[test]
fn a_midi_node_names_its_device_apart_from_its_label() {
    let t = topology(MIDI_ONLY, false);
    assert_eq!(t.nodes[0].device.as_deref(), Some("any port"));
    let named = r#"
local a = daw.instrument({})
local pads = daw.input.midi({ device = daw.input.midi.device({ name = "minilogue" }) })
pads:connect(a)
return daw.scene({ input = { pads } })
"#;
    let t = topology(named, false);
    assert_eq!(t.nodes[0].label, "midi");
    assert_eq!(t.nodes[0].device.as_deref(), Some("minilogue"));
    let others = t.nodes.iter().skip(1).filter_map(|n| n.device.as_deref());
    assert_eq!(others.count(), 0);
}

#[test]
fn the_keyboard_counts_its_voices_after_the_player_takes_the_instruments() {
    let mut scene = scene(FIVE_NOTES_ONE_KEYBOARD);
    // as `Session::open` hands them to the player before wiring the graph
    let taken = std::mem::take(&mut scene.timeline.instruments);
    assert_eq!(taken[0].voice_count(), 5);
    let streams = Streams {
        output: 0,
        input: None,
        pools: (0..scene.reports.len()).map(|i| 2 + i).collect(),
    };
    let t = Topology::new(&scene, false, "test device", &streams);
    let keyboard = t
        .nodes
        .iter()
        .position(|n| n.role == Role::Keyboard)
        .unwrap();
    assert_eq!(t.nodes[keyboard].voices, 5);
}

fn last_line(t: &Topology, grid: &Grid) -> usize {
    (0..t.nodes.len()).map(|n| grid.line(n)).max().unwrap()
}
