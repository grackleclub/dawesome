use ratatui::buffer::Cell;
use ratatui::style::{Color, Modifier};
use ratatui::text::Line;

use super::*;
use crate::graph::{Role, Streams};
use crate::script::load_source;
use crate::view::monitor::Tiny;

const DEFAULT_SCENE: &str = include_str!("../../../lua/stock/scene/default.lua");

const TWO_VOICES_ONE_KEYBOARD: &str = r"
local a, b = daw.instrument({}), daw.instrument({})
local keys = daw.input.keyboard({})
keys:connect(a)
keys:connect(b)
return daw.scene({ input = { keys } })
";

const MORPH_AND_LEAD: &str = include_str!("../../../tests/lua/cases/morph_and_lead.lua");

const NO_FILTER: &str = r"
local a = daw.instrument({})
local keys = daw.input.keyboard({})
keys:connect(a)
return daw.scene({ input = { keys } })
";

const KEYS: [Option<Key>; Monitor::COUNT] = [
    Some(Key::Char('o')),
    Some(Key::Char('s')),
    Some(Key::Char('p')),
    Some(Key::Char('P')),
    Some(Key::Char('t')),
];

fn topology(source: &str, audio_in: bool) -> Topology {
    let scene = load_source(source, "test", 48000).unwrap();
    let streams = Streams {
        output: 0,
        input: audio_in.then_some(1),
        pools: (0..scene.reports.len()).map(|i| 2 + i).collect(),
    };
    Topology::new(&scene, audio_in, "test device", &streams)
}

/// Every monitor on each tapped node.
fn shown(t: &Topology) -> Vec<[bool; Monitor::COUNT]> {
    t.nodes
        .iter()
        .map(|n| match n.role {
            Role::AudioIn | Role::Instrument(_) | Role::Output => [true; Monitor::COUNT],
            _ => [false; Monitor::COUNT],
        })
        .collect()
}

fn text(buffer: &Buffer) -> String {
    let area = buffer.area;
    (area.top()..area.bottom())
        .map(|y| {
            (area.left()..area.right())
                .map(|x| buffer[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

const TINIES: Tinies<'static> = [
    Tiny::Scope {
        wave: &[],
        trace: Color::Green,
        grid: Color::DarkGray,
    },
    Tiny::Spectrum {
        amplitudes: &[],
        floor_db: -60.0,
        bars: Color::Cyan,
        floor: Color::Cyan,
    },
    Tiny::Peak {
        level: 0.5,
        clipped: false,
        quiet: Color::Blue,
        ink: Color::Green,
        warn: Color::Yellow,
        warn_at: 1.0,
        clip: Color::Red,
    },
    Tiny::PeakHistory {
        frames: [&[], &[]],
        ink: Color::Green,
        clip: Color::Red,
        quiet: Color::Blue,
    },
    crate::view::monitor::tuner_tiny(None, None),
];

fn drawn_with(
    t: &Topology,
    focus: usize,
    mode: Mode,
    area: Rect,
    bodies: &[Vec<Row>],
) -> (Buffer, Vec<Rect>) {
    drawn_muted(t, focus, mode, area, bodies, &launched(t), None)
}

/// Only the audio input starts muted.
fn launched(t: &Topology) -> Vec<bool> {
    t.nodes.iter().map(|n| n.role == Role::AudioIn).collect()
}

/// [`drawn_with`] with `muted` and `words`.
fn drawn_muted(
    t: &Topology,
    focus: usize,
    mode: Mode,
    area: Rect,
    bodies: &[Vec<Row>],
    muted: &[bool],
    words: Option<&Words>,
) -> (Buffer, Vec<Rect>) {
    drawn_in(&look(), t, focus, mode, area, bodies, muted, words)
}

/// [`drawn_muted`] in `look`.
#[allow(clippy::too_many_arguments)]
fn drawn_in(
    look: &Look,
    t: &Topology,
    focus: usize,
    mode: Mode,
    area: Rect,
    bodies: &[Vec<Row>],
    muted: &[bool],
    words: Option<&Words>,
) -> (Buffer, Vec<Rect>) {
    let grid = Grid::new(t);
    let shown = shown(t);
    let monitors = vec![TINIES; t.nodes.len()];
    let graph = Graph {
        topology: t,
        grid: &grid,
        focus: Some(focus),
        mode,
        shown: &shown,
        monitors: &monitors,
        look,
        keys: &KEYS,
        bodies,
        words,
        overflows: &[],
        muted,
        mute: "m",
    };
    let areas = graph.laid(area).areas().to_vec();
    let mut buffer = Buffer::empty(area);
    graph.render(area, &mut buffer);
    (buffer, areas)
}

fn render(t: &Topology, focus: usize, mode: Mode, area: Rect) -> Buffer {
    drawn_with(t, focus, mode, area, &[]).0
}

fn boxes(source: &str, audio_in: bool, width: u16, height: u16) -> (Topology, Vec<Rect>, Buffer) {
    let t = topology(source, audio_in);
    let area = Rect::new(0, 0, width, height);
    let (buffer, areas) = drawn_with(&t, 0, Mode::Navigate, area, &[]);
    (t, areas, buffer)
}

fn look() -> Look {
    Look::new(&crate::script::config_defaults().tui)
}

fn drawn_graph(source: &str, audio_in: bool, width: u16, height: u16) -> String {
    let t = topology(source, audio_in);
    text(&render(
        &t,
        0,
        Mode::Navigate,
        Rect::new(0, 0, width, height),
    ))
}

fn node(t: &Topology, label: &str) -> usize {
    t.nodes.iter().position(|n| n.label == label).unwrap()
}

fn row(buffer: &Buffer, y: u16, from: u16, to: u16) -> String {
    (from..to).map(|x| buffer[(x, y)].symbol()).collect()
}

#[test]
fn every_node_is_a_box_as_tall_as_what_it_shows() {
    let (t, areas, buffer) = boxes(DEFAULT_SCENE, true, 240, 40);
    for (node, area) in t.nodes.iter().zip(&areas) {
        let (x, y, right, bottom) = (area.x, area.y, area.right() - 1, area.bottom() - 1);
        let first = node.label.chars().next().unwrap().to_string();
        assert_eq!(buffer[(x, y)].symbol(), "┌", "{}", node.label);
        assert_eq!(buffer[(x + 2, y)].symbol(), first, "{}", node.label);
        assert_eq!(buffer[(right, y)].symbol(), "┐", "{}", node.label);
        assert_eq!(buffer[(x, bottom)].symbol(), "└", "{}", node.label);
        assert_eq!(buffer[(right, bottom)].symbol(), "┘", "{}", node.label);
    }
    // the output's monitors: a name over two rows each for the scope,
    // spectrum, peak history and tuner, and borders; its line's nodes
    // match it; no monitors, a line
    let tall = |label| areas[node(&t, label)].height;
    assert_eq!(tall("morph"), 14);
    assert_eq!(tall("input.audio"), 14);
    assert_eq!(tall("test device"), 14);
    assert_eq!(tall("qwerty"), 3);
}

#[test]
fn a_source_sits_a_blank_row_under_the_one_above_it() {
    let (t, areas, _) = boxes(DEFAULT_SCENE, false, 240, 30);
    let (keys, midi) = (areas[node(&t, "qwerty")], areas[node(&t, "midi")]);
    assert_eq!(midi.y, keys.bottom() + 1);
}

#[test]
fn a_row_is_as_tall_as_its_tallest_node() {
    let (t, areas, _) = boxes(MORPH_AND_LEAD, false, 240, 40);
    let (morph, lead) = (areas[node(&t, "morph")], areas[node(&t, "lead")]);
    assert_eq!(lead.y, morph.bottom());
    // what feeds no voice starts under every row
    let (t, areas, _) = boxes(DEFAULT_SCENE, true, 240, 40);
    let (out, input) = (
        areas[node(&t, "test device")],
        areas[node(&t, "input.audio")],
    );
    assert_eq!(input.y, out.bottom());
}

#[test]
fn the_default_graph_fits_120_columns_unclipped() {
    // a 120-column terminal, less the pane's borders
    for audio_in in [false, true] {
        let (t, areas, buffer) = boxes(DEFAULT_SCENE, audio_in, 118, 40);
        for (node, area) in t.nodes.iter().zip(&areas) {
            let len = node.label.chars().count() as u16;
            let label = row(&buffer, area.y, area.x + 2, area.x + 2 + len);
            assert_eq!(label, node.label, "{audio_in}");
            assert_eq!(
                buffer[(area.right() - 1, area.y)].symbol(),
                "┐",
                "{}",
                node.label
            );
        }
        let right = areas.iter().map(|area| area.right()).max().unwrap();
        assert!(right <= 118, "{audio_in} {right}");
    }
}

#[test]
fn a_voice_names_its_monitors_peak_first() {
    let (t, areas, buffer) = boxes(DEFAULT_SCENE, false, 240, 24);
    let morph = areas[node(&t, "morph")];
    let (x, y) = (morph.x, morph.y + 1);
    assert_eq!(row(&buffer, y, x, x + 19), "│peak│ oscilloscope");
    // half a peak over eleven rows: the lower five and a half filled
    assert_eq!(row(&buffer, y + 11, x + 1, x + 5), " ██ ");
    assert_eq!(row(&buffer, y + 7, x + 1, x + 5), " ██ ");
    assert_eq!(row(&buffer, y + 6, x + 1, x + 5), " ▄▄ ");
    assert_eq!(buffer[(x + 2, y + 5)].symbol(), " ");
    assert_eq!(buffer[(x + 2, y + 1)].symbol(), " ");
}

#[test]
fn a_node_lists_its_body() {
    let t = topology(DEFAULT_SCENE, false);
    let keyboard = node(&t, "qwerty");
    let mut bodies = vec![Vec::new(); t.nodes.len()];
    bodies[keyboard] = vec![Row::pair("oct", "+0"), Row::pair("last", "a")];
    let area = Rect::new(0, 0, 240, 20);
    let (buffer, areas) = drawn_with(&t, 0, Mode::Navigate, area, &bodies);
    let at = areas[keyboard];
    assert_eq!(at.width, 12);
    let (from, to) = (at.x + 2, at.right() - 2);
    let gap = usize::from(to - from) - 5;
    assert_eq!(
        row(&buffer, at.y + 1, from, to),
        format!("oct{}+0", " ".repeat(gap))
    );
    assert_eq!(
        row(&buffer, at.y + 2, from, to),
        format!("last{}a", " ".repeat(gap))
    );
}

#[test]
fn an_edge_arrives_on_a_boxs_row_of_names() {
    let (t, areas, buffer) = boxes(DEFAULT_SCENE, false, 240, 20);
    let morph = areas[node(&t, "morph")];
    assert_eq!(buffer[(morph.x - 2, morph.y + 1)].symbol(), "▶");
}

#[test]
fn a_row_number_sits_beside_its_voices_top_border() {
    let (t, areas, buffer) = boxes(DEFAULT_SCENE, false, 240, 20);
    let morph = areas[node(&t, "morph")];
    assert_eq!(buffer[(1, morph.y)].symbol(), "1");
}

#[test]
fn row_numbers_take_the_shortcut_color_only_in_normal() {
    let t = topology(DEFAULT_SCENE, false);
    let area = Rect::new(0, 0, 120, 12);
    let drawn = |mode: Mode| drawn_in(&wired(), &t, 0, mode, area, &[], &launched(&t), None).0;
    let buffer = drawn(Mode::Navigate);
    assert_eq!(buffer[(1, 0)].symbol(), "1");
    assert_eq!(buffer[(1, 0)].fg, KEY);
    let buffer = drawn(Mode::Instrument);
    assert_eq!(buffer[(1, 0)].fg, DIM);
}

#[test]
fn a_name_takes_its_key_in_the_shortcut_color_only_in_normal() {
    let t = topology(DEFAULT_SCENE, false);
    let area = Rect::new(0, 0, 240, 20);
    let focus = node(&t, "morph");
    let (buffer, areas) = drawn_in(
        &wired(),
        &t,
        focus,
        Mode::Navigate,
        area,
        &[],
        &launched(&t),
        None,
    );
    let morph = areas[focus];
    let (x, y) = (morph.x + 1, morph.y + 1);
    assert_eq!(buffer[(x, y)].fg, KEY);
    assert!(buffer[(x, y)].modifier.contains(Modifier::BOLD));
    assert_ne!(buffer[(x + 1, y)].fg, KEY);
    assert!(!buffer[(x + 1, y)].modifier.contains(Modifier::BOLD));
    let buffer = render(&t, focus, Mode::Instrument, area);
    assert_eq!(buffer[(x, y)].symbol(), "p");
    assert_eq!(buffer[(x, y)].fg, Color::Reset);
}

#[test]
fn the_first_line_of_boxes_starts_at_the_top_row() {
    for source in [DEFAULT_SCENE, NO_FILTER] {
        let t = topology(source, false);
        let buffer = render(&t, 0, Mode::Navigate, Rect::new(0, 0, 120, 12));
        // no header: the row number and the first box's corner on row 0
        assert_eq!(buffer[(1, 0)].symbol(), "1");
        assert_eq!(buffer[(3, 0)].symbol(), "┌");
        let names = ["in", "voice", "sum", "mix", "out"];
        let top: String = (0..120).map(|x| buffer[(x, 0)].symbol()).collect();
        assert!(
            top.split_whitespace().all(|word| !names.contains(&word)),
            "{top}"
        );
    }
}

#[test]
fn an_empty_column_takes_no_room() {
    let (_, with) = {
        let t = topology(NO_FILTER, false);
        let (b, a) = drawn_with(&t, 0, Mode::Navigate, Rect::new(0, 0, 240, 20), &[]);
        (b, a)
    };
    let t = topology(NO_FILTER, false);
    let out = node(&t, "test device");
    let sum = t.nodes.iter().position(|n| n.label == "Σ").unwrap();
    // the empty mix band is only the two gaps around it
    assert_eq!(with[out].x - with[sum].right(), 8);
}

#[test]
fn a_source_joining_from_below_bends_up() {
    let text = drawn_graph(DEFAULT_SCENE, false, 120, 18);
    let lines: Vec<&str> = text.lines().collect();
    let midi = lines.iter().position(|l| l.contains("┌ midi ")).unwrap();
    // the voice it joins runs on beside it
    assert!(lines[midi + 1].contains("│ ────┘ "), "{text}");
}

#[test]
fn a_fork_branches_down_to_the_second_voice() {
    let text = drawn_graph(TWO_VOICES_ONE_KEYBOARD, false, 160, 18);
    assert!(text.contains("──┬─▶"), "{text}");
    assert!(text.contains("└─▶"), "{text}");
}

#[test]
fn audio_in_runs_on_under_the_voices_and_moves_none() {
    let (without, bare, _) = boxes(DEFAULT_SCENE, false, 240, 40);
    let (with, areas, _) = boxes(DEFAULT_SCENE, true, 240, 40);
    let (input, morph) = (
        areas[node(&with, "input.audio")],
        areas[node(&with, "morph")],
    );
    assert_eq!(morph, bare[node(&without, "morph")]);
    assert!(input.right() > morph.x);
    assert!(input.y >= morph.bottom());
}

#[test]
fn audio_in_draws_a_muted_edge() {
    let (t, areas, buffer) = boxes(DEFAULT_SCENE, true, 240, 40);
    let input = areas[node(&t, "input.audio")];
    let y = input.y + 1;
    let exit = &buffer[(input.right() - 1, y)];
    assert_eq!(exit.symbol(), "m");
    assert_eq!(exit.fg, look().color.log_error);
    // dashed from past its border, under the voices, to the sum's bend
    let sum = areas[node(&t, "Σ")];
    for x in input.right() + 1..sum.x - 4 {
        let cell = &buffer[(x, y)];
        assert_eq!(cell.symbol(), "╌", "{x}");
        assert_eq!(cell.fg, look().color.graph_inactive, "{x}");
    }
}

/// Morph and lead with audio in, focused on `focus`.
fn exits(muted: &[(&str, bool)], focus: &str) -> (Topology, Vec<Rect>, Buffer) {
    exits_in(&look(), muted, focus)
}

/// [`exits`] in `look`.
fn exits_in(look: &Look, muted: &[(&str, bool)], focus: &str) -> (Topology, Vec<Rect>, Buffer) {
    let t = topology(MORPH_AND_LEAD, true);
    let mut flags = launched(&t);
    for &(label, on) in muted {
        flags[node(&t, label)] = on;
    }
    let words = Words {
        left: None,
        right: Some([Line::from(""), Line::from("")]),
    };
    let area = Rect::new(0, 0, 240, 20);
    let (buffer, areas) = drawn_in(
        look,
        &t,
        node(&t, focus),
        Mode::Navigate,
        area,
        &[],
        &flags,
        Some(&words),
    );
    (t, areas, buffer)
}

/// The cell where `label`'s edge leaves its right border.
fn exit<'a>(t: &Topology, areas: &[Rect], buffer: &'a Buffer, label: &str) -> &'a Cell {
    let at = areas[node(t, label)];
    &buffer[(at.right() - 1, at.y + 1)]
}

#[test]
fn a_focused_unmuted_voice_shows_the_mute_key_in_the_shortcut_color() {
    let (t, areas, buffer) = exits(&[], "morph");
    let cell = exit(&t, &areas, &buffer, "morph");
    assert_eq!(cell.symbol(), "m");
    assert_eq!(cell.fg, look().color.shortcut);
}

#[test]
fn a_muted_voice_shows_the_mute_key_in_red_focused_or_not() {
    for focus in ["morph", "Σ"] {
        let (t, areas, buffer) = exits(&[("morph", true)], focus);
        let cell = exit(&t, &areas, &buffer, "morph");
        assert_eq!(cell.symbol(), "m", "{focus}");
        assert_eq!(cell.fg, look().color.log_error, "{focus}");
    }
}

#[test]
fn an_unfocused_unmuted_voice_keeps_its_border() {
    let (t, areas, buffer) = exits(&[], "Σ");
    let cell = exit(&t, &areas, &buffer, "morph");
    assert_eq!(cell.symbol(), "│");
    assert_eq!(cell.fg, Color::Reset);
}

#[test]
fn a_node_without_focus_on_the_tree_shows_no_key_unless_muted() {
    let t = topology(DEFAULT_SCENE, true);
    let area = Rect::new(0, 0, 240, 20);
    let at = node(&t, "morph");
    let (buffer, areas) = drawn_muted(&t, at, Mode::Navigate, area, &[], &launched(&t), None);
    assert_eq!(exit(&t, &areas, &buffer, "morph").symbol(), "│");
}

#[test]
fn a_muted_voice_draws_its_edge_dim_and_dashed_to_the_sum() {
    // lead shares morph's bend, which stays solid unless both are muted
    let (t, areas, buffer) = exits(&[("morph", true), ("lead", true)], "Σ");
    let (voice, sum) = (areas[node(&t, "morph")], areas[node(&t, "Σ")]);
    let y = voice.y + 1;
    let dim = look().color.graph_inactive;
    for x in voice.right() + 1..sum.x - 2 {
        let cell = &buffer[(x, y)];
        assert_eq!(cell.fg, dim, "{x}");
        assert_ne!(cell.symbol(), "─", "{x}");
    }
    let dashed = (voice.right() + 1..sum.x - 2).filter(|&x| buffer[(x, y)].symbol() == "╌");
    assert!(dashed.count() > 1);
    let arrow = &buffer[(sum.x - 2, y)];
    assert_eq!((arrow.symbol(), arrow.fg), ("▶", dim));
}

const LIVE: Color = Color::Indexed(41);
const DIM: Color = Color::Indexed(42);
const KEY: Color = Color::Indexed(43);

/// A look whose edge and shortcut roles are test colors.
fn wired() -> Look {
    let mut config = crate::script::config_defaults().tui;
    config.colors.shortcut = KEY;
    config.colors.graph_live = LIVE;
    config.colors.graph_inactive = DIM;
    Look::new(&config)
}

#[test]
fn an_unmuted_voice_draws_its_edge_solid_and_its_arrow_live() {
    let (t, areas, buffer) = exits_in(&wired(), &[], "Σ");
    let (voice, sum) = (areas[node(&t, "morph")], areas[node(&t, "Σ")]);
    let y = voice.y + 1;
    for x in voice.right() + 1..sum.x - 2 {
        let cell = &buffer[(x, y)];
        assert_eq!(cell.fg, LIVE, "{x}");
        assert_ne!(cell.symbol(), "╌", "{x}");
    }
    let arrow = &buffer[(sum.x - 2, y)];
    assert_eq!((arrow.symbol(), arrow.fg), ("▶", LIVE));
}

#[test]
fn the_sums_arrow_is_live_while_any_edge_into_it_is() {
    for (muted, color) in [
        (&[("morph", true)][..], LIVE),
        (&[("lead", true)][..], LIVE),
        (&[("morph", true), ("lead", true)][..], DIM),
    ] {
        let (t, areas, buffer) = exits_in(&wired(), muted, "Σ");
        let (voice, sum) = (areas[node(&t, "morph")], areas[node(&t, "Σ")]);
        let arrow = &buffer[(sum.x - 2, voice.y + 1)];
        assert_eq!((arrow.symbol(), arrow.fg), ("▶", color), "{muted:?}");
    }
}

#[test]
fn out_shows_its_mute_key_halfway_down_its_right_border() {
    let (t, areas, buffer) = exits(&[("test device", true)], "Σ");
    let out = areas[node(&t, "test device")];
    let cell = &buffer[(out.right() - 1, out.y + out.height / 2)];
    assert_eq!((cell.symbol(), cell.fg), ("m", look().color.log_error));
}

#[test]
fn the_sum_and_inputs_never_show_the_mute_key() {
    let (t, areas, buffer) = exits(&[], "Σ");
    assert_eq!(exit(&t, &areas, &buffer, "Σ").symbol(), "│");
    let (t, areas, buffer) = exits(&[], "qwerty");
    assert_eq!(exit(&t, &areas, &buffer, "qwerty").symbol(), "│");
}

#[test]
fn a_label_truncates_only_when_that_makes_the_graph_fit() {
    let (_, areas, _) = boxes(DEFAULT_SCENE, false, 240, 20);
    let full = areas.iter().map(|area| area.right()).max().unwrap();
    // one cell short: the longest labels cut a cell
    let text = drawn_graph(DEFAULT_SCENE, false, full - 1, 20);
    assert!(text.contains("┌ lowpa… "), "{text}");
    assert!(!text.contains('·'), "{text}");
    // far too narrow to fit: whole labels, clipped
    let text = drawn_graph(DEFAULT_SCENE, false, 40, 20);
    assert!(text.contains("┌ qwerty "), "{text}");
    assert!(!text.contains('…'), "{text}");
}

#[test]
fn the_focused_nodes_border_and_reversed_label_take_the_modes_color() {
    let t = topology(DEFAULT_SCENE, false);
    let morph = node(&t, "morph");
    let look = look();
    let area = Rect::new(0, 0, 240, 20);
    for (mode, color) in [
        (Mode::Navigate, look.color.navigate),
        (Mode::Instrument, look.color.instrument),
    ] {
        let (buffer, areas) = drawn_with(&t, morph, mode, area, &[]);
        let at = areas[morph];
        let (right, bottom) = (at.right() - 1, at.bottom() - 1);
        for cell in [
            (at.x, at.y),
            (at.x + 8, at.y),
            (right - 1, at.y),
            (right, at.y),
            (at.x, at.y + 1),
            (right, at.y + 2),
            (at.x, bottom),
            (right - 1, bottom),
            (right, bottom),
        ] {
            assert_eq!(buffer[cell].fg, color, "{mode:?} {cell:?}");
        }
        for x in at.x + 1..at.x + 8 {
            let label = &buffer[(x, at.y)];
            assert_eq!(label.fg, color, "{mode:?} {x}");
            assert!(label.modifier.contains(Modifier::REVERSED), "{mode:?} {x}");
        }
        assert_eq!(buffer[(at.x + 2, at.y)].symbol(), "m");
        let keyboard = areas[node(&t, "qwerty")];
        assert_eq!(
            buffer[(keyboard.x, keyboard.y)].fg,
            Color::Reset,
            "{mode:?}"
        );
        let other = &buffer[(keyboard.x + 2, keyboard.y)];
        assert_eq!(other.fg, Color::Reset, "{mode:?}");
        assert!(!other.modifier.contains(Modifier::REVERSED), "{mode:?}");
    }
}

#[test]
fn each_nodes_area_is_its_box_off_the_corner() {
    let t = topology(DEFAULT_SCENE, true);
    let area = Rect::new(1, 1, 240, 20);
    let (buffer, areas) = drawn_with(&t, 0, Mode::Navigate, area, &[]);
    for (node, spot) in t.nodes.iter().zip(&areas) {
        assert_eq!(buffer[(spot.x, spot.y)].symbol(), "┌", "{}", node.label);
    }
}

#[test]
fn any_size_draws_without_panic() {
    for (w, h) in [(0, 0), (1, 1), (10, 2), (200, 60)] {
        drawn_graph(TWO_VOICES_ONE_KEYBOARD, true, w, h);
    }
}

#[test]
fn every_small_size_draws_without_panic() {
    let t = topology(DEFAULT_SCENE, true);
    for width in 0..64 {
        for height in 0..14 {
            // offset, so a widget writing outside its area would panic
            render(&t, 0, Mode::Instrument, Rect::new(3, 2, width, height));
        }
    }
}

#[test]
fn a_box_cut_by_the_edge_stays_open_there_and_marks_the_cut() {
    let t = topology(DEFAULT_SCENE, true);
    let area = Rect::new(0, 0, 70, 30);
    let (buffer, areas) = drawn_with(&t, 0, Mode::Navigate, area, &[]);
    let lowpass = areas[node(&t, "lowpass")];
    assert_eq!(lowpass.right(), area.right());
    let edge = lowpass.right() - 1;
    assert_eq!(buffer[(edge, lowpass.y)].symbol(), "›");
    for y in lowpass.y + 1..lowpass.bottom() {
        assert!(
            !["│", "┐", "┘"].contains(&buffer[(edge, y)].symbol()),
            "{y}"
        );
    }
    let morph = areas[node(&t, "morph")];
    assert_eq!(buffer[(morph.right() - 1, morph.y)].symbol(), "┐");
    // cut at the bottom: no closing border there
    let area = Rect::new(0, 0, 200, 2);
    let (buffer, areas) = drawn_with(&t, 0, Mode::Navigate, area, &[]);
    let keys = areas[node(&t, "qwerty")];
    assert_eq!(keys.bottom(), area.bottom());
    let bottom = keys.bottom() - 1;
    assert_ne!(buffer[(keys.x, bottom)].symbol(), "└");
    assert_ne!(buffer[(keys.x + 2, bottom)].symbol(), "─");
}

#[test]
fn every_line_is_numbered_at_its_node() {
    let (t, areas, buffer) = boxes(DEFAULT_SCENE, true, 240, 40);
    for (number, label) in [(" 1", "morph"), (" 2", "midi"), (" 3", "input.audio")] {
        let y = areas[node(&t, label)].y;
        assert_eq!(row(&buffer, y, 0, 2), number, "{label}");
    }
}
