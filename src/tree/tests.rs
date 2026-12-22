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
fn the_default_scene_is_one_row_into_the_filter() {
    let t = topology(DEFAULT_SCENE, false);
    let labels: Vec<_> = t
        .nodes
        .iter()
        .map(|n| (n.column, n.label.as_str()))
        .collect();
    assert_eq!(
        labels,
        [
            (Column::In, "qwerty"),
            (Column::In, "midi"),
            (Column::Voice, "morph"),
            (Column::Sum, "Σ"),
            (Column::Mix, "lowpass"),
            (Column::Out, "test device"),
        ]
    );
    let grid = Grid::new(&t);
    assert_eq!(grid.row_voice(1), Some(2));
    assert_eq!(grid.row_voice(2), None);
}

#[test]
fn audio_in_adds_a_muted_through_row() {
    let t = topology(DEFAULT_SCENE, true);
    let through = t
        .nodes
        .iter()
        .position(|n| n.role == Role::Through)
        .unwrap();
    let edge = t.edges.iter().find(|e| e.from == through).unwrap();
    assert!(edge.muted);
    assert_eq!(Grid::new(&t).row_voice(2), Some(through));
    let mic = t.nodes.iter().position(|n| n.role == Role::Mic).unwrap();
    assert!(t
        .edges
        .iter()
        .any(|e| e.from == mic && e.to == through && !e.muted));
}

#[test]
fn a_keyboard_feeding_two_voices_forks_to_two_rows() {
    let t = topology(TWO_VOICES_ONE_KEYBOARD, false);
    let grid = Grid::new(&t);
    assert!(grid.row_voice(2).is_some());
    assert_eq!(grid.row_voice(3), None);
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
    assert!(grid.row_voice(9).is_some());
    assert_eq!(grid.row_voice(10), None);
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
    let first = grid.row_voice(1).unwrap();
    assert_eq!(grid.step(first, Dir::Down), grid.row_voice(2));
    assert_eq!(
        t.nodes[grid.step(first, Dir::Left).unwrap()].role,
        Role::Keyboard
    );
    assert_eq!(
        t.nodes[grid.step(first, Dir::Right).unwrap()].role,
        Role::Sum
    );
    assert_eq!(grid.step(grid.row_voice(3).unwrap(), Dir::Down), None);
}

#[test]
fn a_midi_only_scene_has_no_keyboard_voice() {
    let t = topology(MIDI_ONLY, false);
    assert_eq!(Grid::new(&t).first_voice_of_keyboard(&t), None);
}

#[test]
fn taps_sit_on_voices_and_the_output_only() {
    let t = topology(DEFAULT_SCENE, true);
    let tapped: Vec<_> = t
        .nodes
        .iter()
        .filter(|n| n.stream.is_some())
        .map(|n| n.role)
        .collect();
    assert_eq!(tapped, [Role::Instrument(0), Role::Through, Role::Output]);
    let through = t.nodes.iter().find(|n| n.role == Role::Through).unwrap();
    assert_eq!(through.stream, Some(1));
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
    let morph = grid.row_voice(1).unwrap();
    assert_eq!(grid.line(morph), grid.line(keys));
}

#[test]
fn a_voice_row_starts_after_the_previous_rows_last_line() {
    let t = topology(TWO_VOICES_ONE_KEYBOARD, false);
    let grid = Grid::new(&t);
    assert_eq!(grid.line(grid.row_voice(1).unwrap()), 0);
    assert_eq!(grid.line(grid.row_voice(2).unwrap()), 1);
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
    let mut scene = scene(DEFAULT_SCENE);
    // as `Session::open` hands them to the player before wiring the tree
    let taken = std::mem::take(&mut scene.timeline.instruments);
    assert_eq!(taken[0].voice_count(), 32);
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
    assert_eq!(t.nodes[keyboard].voices, 32);
}

/// The tree's last drawn line.
fn last_line(t: &Topology, grid: &Grid) -> usize {
    (0..t.nodes.len()).map(|n| grid.line(n)).max().unwrap()
}
