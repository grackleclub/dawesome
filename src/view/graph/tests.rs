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

const FILTERED_VOICE: &str =
    include_str!("../../../tests/lua/cases/keyboard_and_midi_into_a_filtered_voice.lua");

const LONG_NAME: &str =
    include_str!("../../../tests/lua/cases/a_voice_named_wider_than_its_monitors.lua");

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

const MUTE: &str = "m";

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
    let drawn = drawn(look, t, focus, mode, area, bodies, muted, words);
    (drawn.buffer, drawn.areas)
}

/// A drawn graph and what it reports of where things went.
struct Drawn {
    buffer: Buffer,
    areas: Vec<Rect>,
    /// the focused node's
    placed: Placed,
    numbers: [Rect; 9],
}

#[allow(clippy::too_many_arguments)]
fn drawn(
    look: &Look,
    t: &Topology,
    focus: usize,
    mode: Mode,
    area: Rect,
    bodies: &[Vec<Row>],
    muted: &[bool],
    words: Option<&Words>,
) -> Drawn {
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
        mute: MUTE,
    };
    let laid = graph.laid(area);
    let mut buffer = Buffer::empty(area);
    let placed = graph.draw(&laid, &mut buffer);
    Drawn {
        areas: laid.areas().to_vec(),
        numbers: graph.numbers(&laid),
        buffer,
        placed,
    }
}

/// [`drawn`] in `NAVIGATE` as launched, with no border words.
fn focused(look: &Look, t: &Topology, focus: usize, area: Rect) -> Drawn {
    drawn(
        look,
        t,
        focus,
        Mode::Navigate,
        area,
        &[],
        &launched(t),
        None,
    )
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

/// The first node playing `role`.
fn find(t: &Topology, role: Role) -> usize {
    t.nodes.iter().position(|n| n.role == role).unwrap()
}

fn row(buffer: &Buffer, y: u16, from: u16, to: u16) -> String {
    (from..to).map(|x| buffer[(x, y)].symbol()).collect()
}

/// The column where `label` starts on `at`'s top row; `None` when it is
/// not there whole.
fn label_at(buffer: &Buffer, at: Rect, label: &str) -> Option<u16> {
    let top = row(buffer, at.y, at.x, at.right());
    let chars = top.find(label).map(|i| top[..i].chars().count())?;
    Some(at.x + u16::try_from(chars).unwrap())
}

/// The nearest inked cell left of `x` on row `y`.
fn inked_left(buffer: &Buffer, x: u16, y: u16) -> Option<u16> {
    (buffer.area.left()..x)
        .rev()
        .find(|&at| buffer[(at, y)].symbol() != " ")
}

/// The nearest inked cell at or right of `x` on row `y`.
fn inked_right(buffer: &Buffer, x: u16, y: u16) -> Option<u16> {
    (x..buffer.area.right()).find(|&at| buffer[(at, y)].symbol() != " ")
}

/// The one arrow pointing into `target`: nothing between it and the box.
fn arrow_into(buffer: &Buffer, target: Rect) -> (u16, u16) {
    let arrows: Vec<(u16, u16)> = (target.top()..target.bottom())
        .filter_map(|y| Some((inked_left(buffer, target.x, y)?, y)))
        .filter(|&at| buffer[at].symbol() == "▶")
        .collect();
    assert_eq!(arrows.len(), 1, "{arrows:?}");
    arrows[0]
}

/// The rows where `at`'s right border holds the mute key.
fn mutes(buffer: &Buffer, at: Rect) -> Vec<u16> {
    (at.top()..at.bottom())
        .filter(|&y| buffer[(at.right() - 1, y)].symbol() == MUTE)
        .collect()
}

#[test]
fn every_node_is_a_box_as_tall_as_what_it_shows() {
    let (t, areas, buffer) = boxes(FILTERED_VOICE, true, 240, 40);
    let shown = shown(&t);
    for (i, (node, area)) in t.nodes.iter().zip(&areas).enumerate() {
        let (x, y, right, bottom) = (area.x, area.y, area.right() - 1, area.bottom() - 1);
        assert_eq!(buffer[(x, y)].symbol(), "┌", "{}", node.label);
        assert_eq!(buffer[(right, y)].symbol(), "┐", "{}", node.label);
        assert_eq!(buffer[(x, bottom)].symbol(), "└", "{}", node.label);
        assert_eq!(buffer[(right, bottom)].symbol(), "┘", "{}", node.label);
        assert!(
            label_at(&buffer, *area, &node.label).is_some(),
            "{}",
            node.label
        );
        let tall = crate::view::node::height(&[], &super::monitors(node, shown[i]));
        assert_eq!(area.height, tall, "{}", node.label);
    }
    let tall = |role| areas[find(&t, role)].height;
    for tapped in [Role::Instrument(0), Role::AudioIn, Role::Output] {
        assert!(tall(Role::Keyboard) < tall(tapped), "{tapped:?}");
    }
}

#[test]
fn a_source_sits_a_blank_row_under_the_one_above_it() {
    let t = topology(FILTERED_VOICE, false);
    let (keys, midi) = (find(&t, Role::Keyboard), find(&t, Role::Midi));
    let grid = Grid::new(&t);
    assert!(grid.line(keys) < grid.line(midi));
    // by the upper one's own height, whatever it lists
    for rows in [0, 3] {
        let mut bodies = vec![Vec::new(); t.nodes.len()];
        bodies[keys] = vec![Row::line("held"); rows];
        let area = Rect::new(0, 0, 240, 30);
        let (_, areas) = drawn_with(&t, 0, Mode::Navigate, area, &bodies);
        assert!(areas[midi].y >= areas[keys].bottom(), "{rows}");
        assert_eq!(areas[midi].x, areas[keys].x, "{rows}");
    }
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
    const PANE: u16 = 120 - 2;
    for audio_in in [false, true] {
        let (t, areas, buffer) = boxes(DEFAULT_SCENE, audio_in, PANE, 40);
        assert!(!text(&buffer).contains('›'), "{audio_in}");
        for (node, area) in t.nodes.iter().zip(&areas) {
            assert!(!area.is_empty(), "{audio_in} {}", node.label);
            assert_eq!(
                buffer[(area.right() - 1, area.y)].symbol(),
                "┐",
                "{audio_in} {}",
                node.label
            );
        }
    }
}

#[test]
fn a_voice_names_its_monitors_peak_first() {
    let t = topology(NO_FILTER, false);
    let voice = find(&t, Role::Instrument(0));
    let drawn = focused(&look(), &t, voice, Rect::new(0, 0, 240, 24));
    let title = |monitor: Monitor| drawn.placed.titles[monitor as usize];
    let (peak, scope) = (title(Monitor::Peak), title(Monitor::Oscilloscope));
    for (monitor, at) in [(Monitor::Peak, peak), (Monitor::Oscilloscope, scope)] {
        let (name, _) = crate::view::node::word(monitor);
        assert_eq!(row(&drawn.buffer, at.y, at.x, at.right()), name);
    }
    assert_eq!(peak.y, scope.y);
    assert!(peak.right() <= scope.x);
    // half a peak: its bar fills the lower half of the rows under its name
    let inner = drawn.areas[voice].bottom() - 1;
    let inked: Vec<bool> = (peak.bottom()..inner)
        .map(|y| {
            !row(&drawn.buffer, y, peak.x, peak.right())
                .trim()
                .is_empty()
        })
        .collect();
    assert_eq!(inked.first(), Some(&false));
    assert_eq!(inked.last(), Some(&true));
    assert!(inked.windows(2).all(|pair| pair[0] <= pair[1]), "{inked:?}");
    let filled = inked.iter().filter(|&&on| on).count();
    assert!(filled.abs_diff(inked.len() - filled) <= 1, "{inked:?}");
}

#[test]
fn a_node_lists_its_body() {
    let t = topology(NO_FILTER, false);
    let keyboard = find(&t, Role::Keyboard);
    let mut bodies = vec![Vec::new(); t.nodes.len()];
    bodies[keyboard] = vec![Row::pair("oct", "+0"), Row::pair("last", "c")];
    let area = Rect::new(0, 0, 240, 20);
    let (buffer, areas) = drawn_with(&t, 0, Mode::Navigate, area, &bodies);
    let at = areas[keyboard];
    let body = &bodies[keyboard];
    let label = t.nodes[keyboard].label.chars().count();
    assert_eq!(at.height, crate::view::node::height(body, &[]));
    assert!(usize::from(at.width) >= crate::view::node::width(label, body, &[]));
    // a row each in order, its value whole and right of its key
    for (y, listed) in (at.y + 1..).zip(body) {
        let line = row(&buffer, y, at.x + 1, at.right() - 1);
        let key = line.find(&listed.key).unwrap();
        let value = line.rfind(&listed.value).unwrap();
        assert!(value >= key + listed.key.len(), "{line}");
    }
}

#[test]
fn an_edge_arrives_on_a_boxs_row_of_names() {
    let t = topology(NO_FILTER, false);
    let (keys, voice) = (find(&t, Role::Keyboard), find(&t, Role::Instrument(0)));
    let drawn = focused(&look(), &t, voice, Rect::new(0, 0, 240, 20));
    let (arrow, y) = arrow_into(&drawn.buffer, drawn.areas[voice]);
    assert_eq!(y, drawn.placed.titles[Monitor::Peak as usize].y);
    // unbroken from past the source's border
    let from = inked_right(&drawn.buffer, drawn.areas[keys].right(), y).unwrap();
    assert!(from < arrow);
    for x in from..arrow {
        assert_ne!(drawn.buffer[(x, y)].symbol(), " ", "{x}");
    }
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
    let t = topology(NO_FILTER, false);
    let voice = find(&t, Role::Instrument(0));
    let area = Rect::new(0, 0, 240, 20);
    let Some(Key::Char(key)) = KEYS[Monitor::Peak as usize] else {
        panic!("the peak has a key");
    };
    // the cells of the peak's name drawn as a key
    let keyed = |mode: Mode| {
        let drawn = drawn(&wired(), &t, voice, mode, area, &[], &launched(&t), None);
        let name = drawn.placed.titles[Monitor::Peak as usize];
        assert!(!name.is_empty());
        let bold = |x: &u16| {
            let cell = &drawn.buffer[(*x, name.y)];
            cell.fg == KEY || cell.modifier.contains(Modifier::BOLD)
        };
        (name.x..name.right())
            .filter(bold)
            .map(|x| {
                let cell = &drawn.buffer[(x, name.y)];
                let bold = cell.modifier.contains(Modifier::BOLD);
                (cell.symbol().to_string(), cell.fg, bold)
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(keyed(Mode::Navigate), [(key.to_string(), KEY, true)]);
    assert!(keyed(Mode::Instrument).is_empty());
}

#[test]
fn the_first_line_of_boxes_starts_at_the_top_row() {
    for source in [FILTERED_VOICE, NO_FILTER] {
        let t = topology(source, false);
        let grid = Grid::new(&t);
        // off the buffer's corner, so the pane's top is not row 0
        let area = Rect::new(2, 3, 240, 12);
        let (buffer, areas) = drawn_with(&t, 0, Mode::Navigate, area, &[]);
        let first = (0..t.nodes.len()).filter(|&i| grid.line(i) == 0);
        for i in first {
            let (at, label) = (areas[i], &t.nodes[i].label);
            assert_eq!(at.y, area.y, "{label}");
            assert_eq!(buffer[(at.x, at.y)].symbol(), "┌", "{label}");
        }
    }
}

#[test]
fn an_empty_column_takes_no_room() {
    // from the sum to the output, and the filter's width when there is one
    let gap = |source: &str| {
        let (t, areas, _) = boxes(source, false, 240, 20);
        let (sum, out) = (areas[find(&t, Role::Sum)], areas[find(&t, Role::Output)]);
        let filter = t.nodes.iter().position(|n| n.role == Role::Filter);
        (out.x - sum.right(), filter.map_or(0, |i| areas[i].width))
    };
    let (with, filter) = gap(FILTERED_VOICE);
    let (without, none) = gap(NO_FILTER);
    assert!(filter > 0);
    assert_eq!(none, 0);
    assert_eq!(without, with - filter);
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
    let (t, areas, buffer) = boxes(TWO_VOICES_ONE_KEYBOARD, false, 160, 40);
    let keys = areas[find(&t, Role::Keyboard)];
    let first = arrow_into(&buffer, areas[find(&t, Role::Instrument(0))]);
    let second = arrow_into(&buffer, areas[find(&t, Role::Instrument(1))]);
    assert!(first.1 < second.1);
    let forks: Vec<u16> = (keys.right()..first.0)
        .filter(|&x| buffer[(x, first.1)].symbol() == "┬")
        .collect();
    assert_eq!(forks.len(), 1, "{forks:?}");
    let fork = forks[0];
    for y in first.1 + 1..second.1 {
        assert_ne!(buffer[(fork, y)].symbol(), " ", "{y}");
    }
    assert_eq!(buffer[(fork, second.1)].symbol(), "└");
    for x in fork..second.0 {
        assert_ne!(buffer[(x, second.1)].symbol(), " ", "{x}");
    }
}

#[test]
fn audio_in_runs_on_under_the_voices_and_moves_none() {
    let (without, bare, _) = boxes(FILTERED_VOICE, false, 240, 40);
    let (with, areas, _) = boxes(FILTERED_VOICE, true, 240, 40);
    let (input, voice) = (
        areas[find(&with, Role::AudioIn)],
        areas[find(&with, Role::Instrument(0))],
    );
    assert_eq!(voice, bare[find(&without, Role::Instrument(0))]);
    assert!(input.right() > voice.x);
    assert!(input.y >= voice.bottom());
}

#[test]
fn audio_in_draws_a_muted_edge() {
    let t = topology(FILTERED_VOICE, true);
    let drawn = focused(&wired(), &t, 0, Rect::new(0, 0, 240, 40));
    let buffer = &drawn.buffer;
    let input = drawn.areas[find(&t, Role::AudioIn)];
    let rows = mutes(buffer, input);
    assert_eq!(rows.len(), 1, "{rows:?}");
    let y = rows[0];
    assert_eq!(buffer[(input.right() - 1, y)].fg, ERROR);
    // dashed from past its border to where it turns up to the sum
    let from = inked_right(buffer, input.right(), y).unwrap();
    let bend = (from..buffer.area.right())
        .find(|&x| buffer[(x, y)].symbol() != "╌")
        .unwrap();
    assert!(bend - from > 1, "{from} {bend}");
    assert_eq!(buffer[(bend, y)].symbol(), "┘");
    for x in from..=bend {
        assert_eq!(buffer[(x, y)].fg, DIM, "{x}");
    }
}

/// Morph and lead with audio in, focused on `focus`.
fn exits(muted: &[(Role, bool)], focus: Role) -> (Topology, Drawn) {
    exits_in(&look(), muted, focus)
}

/// [`exits`] in `look`.
fn exits_in(look: &Look, muted: &[(Role, bool)], focus: Role) -> (Topology, Drawn) {
    let t = topology(MORPH_AND_LEAD, true);
    let mut flags = launched(&t);
    for &(role, on) in muted {
        flags[find(&t, role)] = on;
    }
    let words = Words {
        left: None,
        right: Some([Line::from(""), Line::from("")]),
    };
    let area = Rect::new(0, 0, 240, 20);
    let drawn = drawn(
        look,
        &t,
        find(&t, focus),
        Mode::Navigate,
        area,
        &[],
        &flags,
        Some(&words),
    );
    (t, drawn)
}

/// The cell where `role`'s edge leaves its right border.
fn exit<'a>(t: &Topology, drawn: &'a Drawn, role: Role) -> &'a Cell {
    let at = drawn.areas[find(t, role)];
    &drawn.buffer[(at.right() - 1, at.y + 1)]
}

/// The voice on the sum's line, and the one under it.
const VOICES: [Role; 2] = [Role::Instrument(0), Role::Instrument(1)];

#[test]
fn a_focused_unmuted_voice_shows_the_mute_key_in_the_shortcut_color() {
    let (t, drawn) = exits(&[], VOICES[0]);
    let cell = exit(&t, &drawn, VOICES[0]);
    assert_eq!(cell.symbol(), MUTE);
    assert_eq!(cell.fg, look().color.shortcut);
}

#[test]
fn a_muted_voice_shows_the_mute_key_in_red_focused_or_not() {
    for focus in [VOICES[0], Role::Sum] {
        let (t, drawn) = exits_in(&wired(), &[(VOICES[0], true)], focus);
        let voice = drawn.areas[find(&t, VOICES[0])];
        let rows = mutes(&drawn.buffer, voice);
        assert_eq!(rows.len(), 1, "{focus:?}");
        let cell = &drawn.buffer[(voice.right() - 1, rows[0])];
        assert_eq!(cell.fg, ERROR, "{focus:?}");
    }
}

#[test]
fn an_unfocused_unmuted_voice_keeps_its_border() {
    let (t, drawn) = exits_in(&wired(), &[], Role::Sum);
    let voice = drawn.areas[find(&t, VOICES[0])];
    assert!(mutes(&drawn.buffer, voice).is_empty());
    for y in voice.top()..voice.bottom() {
        let cell = &drawn.buffer[(voice.right() - 1, y)];
        assert_ne!(cell.symbol(), " ", "{y}");
        assert!(![KEY, ERROR].contains(&cell.fg), "{y}");
    }
}

#[test]
fn the_mute_key_is_styled_only_while_muted_or_focused() {
    let look = wired();
    let badge = look.key(Mode::Navigate);
    assert_eq!(mute_style(false, None, &look), None);
    assert_eq!(mute_style(false, Some(badge), &look), Some(badge));
    for focused in [None, Some(badge)] {
        let fg = mute_style(true, focused, &look).and_then(|style| style.fg);
        assert_eq!(fg, Some(ERROR), "{focused:?}");
    }
}

#[test]
fn a_node_without_focus_on_the_tree_shows_no_key_unless_muted() {
    let t = topology(FILTERED_VOICE, true);
    let (voice, input) = (find(&t, Role::Instrument(0)), find(&t, Role::AudioIn));
    let drawn = focused(&look(), &t, voice, Rect::new(0, 0, 240, 40));
    assert!(mutes(&drawn.buffer, drawn.areas[voice]).is_empty());
    assert_eq!(drawn.placed.mute, Rect::default());
    assert_eq!(mutes(&drawn.buffer, drawn.areas[input]).len(), 1);
}

#[test]
fn a_muted_voice_draws_its_edge_dim_and_dashed_to_the_sum() {
    // lead shares morph's bend, which stays solid unless both are muted
    let muted = [(VOICES[0], true), (VOICES[1], true)];
    let (t, drawn) = exits_in(&wired(), &muted, Role::Sum);
    let buffer = &drawn.buffer;
    let voice = drawn.areas[find(&t, VOICES[0])];
    let (arrow, y) = arrow_into(buffer, drawn.areas[find(&t, Role::Sum)]);
    assert_eq!(buffer[(arrow, y)].fg, DIM);
    let from = inked_right(buffer, voice.right(), y).unwrap();
    for x in from..arrow {
        let cell = &buffer[(x, y)];
        assert_eq!(cell.fg, DIM, "{x}");
        assert!(![" ", "─"].contains(&cell.symbol()), "{x}");
    }
    let dashed = (from..arrow).filter(|&x| buffer[(x, y)].symbol() == "╌");
    assert!(dashed.count() > 1);
}

const LIVE: Color = Color::Indexed(41);
const DIM: Color = Color::Indexed(42);
const KEY: Color = Color::Indexed(43);
const ERROR: Color = Color::Indexed(44);
const NAVIGATE: Color = Color::Indexed(45);
const INSTRUMENT: Color = Color::Indexed(46);

/// A look whose edge, key, error and focus roles are test colors.
fn wired() -> Look {
    let mut config = crate::script::config_defaults().tui;
    config.colors.shortcut = KEY;
    config.colors.graph_live = LIVE;
    config.colors.graph_inactive = DIM;
    config.colors.log_error = ERROR;
    config.colors.navigate = NAVIGATE;
    config.colors.instrument = INSTRUMENT;
    Look::new(&config)
}

#[test]
fn an_unmuted_voice_draws_its_edge_solid_and_its_arrow_live() {
    let (t, drawn) = exits_in(&wired(), &[], Role::Sum);
    let buffer = &drawn.buffer;
    let voice = drawn.areas[find(&t, VOICES[0])];
    let (arrow, y) = arrow_into(buffer, drawn.areas[find(&t, Role::Sum)]);
    assert_eq!(buffer[(arrow, y)].fg, LIVE);
    let from = inked_right(buffer, voice.right(), y).unwrap();
    assert!(from < arrow);
    for x in from..arrow {
        let cell = &buffer[(x, y)];
        assert_eq!(cell.fg, LIVE, "{x}");
        assert!(![" ", "╌"].contains(&cell.symbol()), "{x}");
    }
}

#[test]
fn the_sums_arrow_is_live_while_any_edge_into_it_is() {
    for (muted, color) in [
        (&[(VOICES[0], true)][..], LIVE),
        (&[(VOICES[1], true)][..], LIVE),
        (&[(VOICES[0], true), (VOICES[1], true)][..], DIM),
    ] {
        let (t, drawn) = exits_in(&wired(), muted, Role::Sum);
        let arrow = arrow_into(&drawn.buffer, drawn.areas[find(&t, Role::Sum)]);
        assert_eq!(drawn.buffer[arrow].fg, color, "{muted:?}");
    }
}

#[test]
fn out_shows_its_mute_key_halfway_down_its_right_border() {
    let (t, drawn) = exits_in(&wired(), &[(Role::Output, true)], Role::Sum);
    let out = drawn.areas[find(&t, Role::Output)];
    let rows = mutes(&drawn.buffer, out);
    assert_eq!(rows.len(), 1, "{rows:?}");
    let y = rows[0];
    assert_eq!(drawn.buffer[(out.right() - 1, y)].fg, ERROR);
    // on the border between its corners
    assert!((out.y + 1..out.bottom() - 1).contains(&y), "{y}");
}

#[test]
fn the_sum_and_inputs_never_show_the_mute_key() {
    for focus in [Role::Sum, Role::Keyboard] {
        let (t, drawn) = exits(&[], focus);
        let at = drawn.areas[find(&t, focus)];
        assert!(mutes(&drawn.buffer, at).is_empty(), "{focus:?}");
        assert_eq!(drawn.placed.mute, Rect::default(), "{focus:?}");
    }
}

#[test]
fn a_label_truncates_only_when_that_makes_the_graph_fit() {
    let t = topology(LONG_NAME, false);
    let (keys, voice) = (find(&t, Role::Keyboard), find(&t, Role::Instrument(0)));
    let draw = |width: u16| {
        let area = Rect::new(0, 0, width, 20);
        drawn_with(&t, 0, Mode::Navigate, area, &[])
    };
    let whole = |buffer: &Buffer, areas: &[Rect], i: usize| {
        label_at(buffer, areas[i], &t.nodes[i].label).is_some()
    };
    let (_, areas) = draw(240);
    let full = areas.iter().map(|area| area.right()).max().unwrap();
    // one cell short: the longest label gives it up, and nothing is clipped
    let (buffer, cut) = draw(full - 1);
    assert!(cut.iter().all(|area| !area.is_empty()));
    assert!(!text(&buffer).contains('›'));
    let top = row(&buffer, cut[voice].y, cut[voice].x, cut[voice].right());
    assert!(top.contains('…'), "{top}");
    assert!(whole(&buffer, &cut, keys));
    // too narrow for the voice alone, so for any cut: whole labels, clipped
    let (buffer, clipped) = draw(areas[voice].width);
    let text = text(&buffer);
    assert!(!text.contains('…'), "{text}");
    assert!(text.contains('›'), "{text}");
    assert!(whole(&buffer, &clipped, keys), "{text}");
}

#[test]
fn the_focused_nodes_border_and_reversed_label_take_the_modes_color() {
    let t = topology(FILTERED_VOICE, false);
    let (keys, voice) = (find(&t, Role::Keyboard), find(&t, Role::Instrument(0)));
    let area = Rect::new(0, 0, 240, 20);
    let reversed = |cell: &Cell| cell.modifier.contains(Modifier::REVERSED);
    for (mode, color) in [(Mode::Navigate, NAVIGATE), (Mode::Instrument, INSTRUMENT)] {
        let drawn = drawn(&wired(), &t, voice, mode, area, &[], &launched(&t), None);
        let buffer = &drawn.buffer;
        let at = drawn.areas[voice];
        let (right, bottom) = (at.right() - 1, at.bottom() - 1);
        let across = (at.x..=right).flat_map(|x| [(x, at.y), (x, bottom)]);
        let down = (at.y..=bottom).flat_map(|y| [(at.x, y), (right, y)]);
        for cell in across.chain(down) {
            assert_eq!(buffer[cell].fg, color, "{mode:?} {cell:?}");
        }
        let label = &t.nodes[voice].label;
        let from = label_at(buffer, at, label).unwrap();
        let len = u16::try_from(label.chars().count()).unwrap();
        for x in from..from + len {
            assert!(reversed(&buffer[(x, at.y)]), "{mode:?} {x}");
        }
        assert!(!reversed(&buffer[(right, at.y)]), "{mode:?}");

        let other = drawn.areas[keys];
        assert_ne!(buffer[(other.x, other.y)].fg, color, "{mode:?}");
        let from = label_at(buffer, other, &t.nodes[keys].label).unwrap();
        assert_ne!(buffer[(from, other.y)].fg, color, "{mode:?}");
        assert!(!reversed(&buffer[(from, other.y)]), "{mode:?}");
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
    let t = topology(FILTERED_VOICE, true);
    let (keys, voice, filter) = (
        find(&t, Role::Keyboard),
        find(&t, Role::Instrument(0)),
        find(&t, Role::Filter),
    );
    let draw = |width: u16, height: u16| {
        let area = Rect::new(0, 0, width, height);
        drawn_with(&t, 0, Mode::Navigate, area, &[])
    };
    let (_, whole) = draw(240, 30);
    // labels shorten before anything is clipped, so only a cut box
    // reaches the edge narrower than it is
    let width = (1..240)
        .rev()
        .find(|&width| {
            let at = draw(width, 30).1[filter];
            at.right() == width && at.width < whole[filter].width
        })
        .unwrap();
    let (buffer, areas) = draw(width, 30);
    let cut = areas[filter];
    let edge = cut.right() - 1;
    assert_eq!(buffer[(edge, cut.y)].symbol(), "›");
    for y in cut.y + 1..cut.bottom() {
        assert!(
            !["│", "┐", "┘"].contains(&buffer[(edge, y)].symbol()),
            "{y}"
        );
    }
    let left = areas[voice];
    assert_eq!(buffer[(left.right() - 1, left.y)].symbol(), "┐");
    // cut at the bottom: no closing border there
    let height = whole[keys].height - 1;
    let (buffer, areas) = draw(240, height);
    let at = areas[keys];
    assert_eq!(at.bottom(), height);
    let last = row(&buffer, at.bottom() - 1, at.x, at.right());
    assert!(!last.contains(['└', '─', '┘']), "{last}");
}

#[test]
fn every_line_is_numbered_at_its_node() {
    let t = topology(FILTERED_VOICE, true);
    let grid = Grid::new(&t);
    let drawn = focused(&look(), &t, 0, Rect::new(0, 0, 240, 40));
    let mut numbered = 0;
    for (number, at) in (1..=9).zip(&drawn.numbers) {
        let Some(node) = grid.row(number) else {
            assert!(at.is_empty(), "{number}");
            continue;
        };
        let label = &t.nodes[node].label;
        assert_eq!(at.y, drawn.areas[node].y, "{label}");
        // what is drawn there, not only where the graph says it went
        let text = row(&drawn.buffer, at.y, at.x, at.right());
        assert_eq!(text.trim().parse::<usize>(), Ok(number), "{label}");
        numbered += 1;
    }
    assert!(numbered > 1);
}
