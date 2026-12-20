use ratatui::style::{Color, Modifier};

use super::*;
use crate::script::load_source;
use crate::tree::{Role, Streams};

const DEFAULT_SCENE: &str = include_str!("../../../lua/stock/scene/default.lua");

const TWO_VOICES_ONE_KEYBOARD: &str = r"
local a, b = daw.instrument({}), daw.instrument({})
local keys = daw.input.keyboard({})
keys:connect(a)
keys:connect(b)
return daw.scene({ input = { keys } })
";

const NO_FILTER: &str = r"
local a = daw.instrument({})
local keys = daw.input.keyboard({})
keys:connect(a)
return daw.scene({ input = { keys } })
";

const FLOORS: [(u16, u16); 4] = [(16, 2), (16, 2), (1, 1), (5, 1)];

/// Scene, then what the session would hold for it at launch.
fn topology(source: &str, audio_in: bool) -> Topology {
    let scene = load_source(source, "test", 48000).unwrap();
    let streams = Streams {
        output: 0,
        input: audio_in.then_some(1),
        pools: (0..scene.reports.len()).map(|i| 2 + i).collect(),
    };
    Topology::new(&scene, audio_in, "test device", &streams)
}

/// Today's launch defaults: voices `o g`, through `o g t`, out `o s g`.
fn shown(t: &Topology) -> Vec<[bool; 4]> {
    t.nodes
        .iter()
        .map(|n| match n.role {
            Role::Instrument(_) => [true, false, true, false],
            Role::Through => [true, false, true, true],
            Role::Output => [true, true, true, false],
            _ => [false; 4],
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

fn render(t: &Topology, focus: usize, mode: Mode, area: Rect) -> Buffer {
    let grid = Grid::new(t);
    let shown = shown(t);
    let monitors = |_node: usize, monitor: Monitor| Tiny {
        monitor,
        wave: &[],
        amplitudes: &[],
        level: 0.5,
        clipped: false,
        reading: None,
        floors: &FLOORS,
    };
    let look = look();
    let mut buffer = Buffer::empty(area);
    Tree {
        topology: t,
        grid: &grid,
        focus,
        mode,
        shown: &shown,
        monitors: &monitors,
        floors: &FLOORS,
        look: &look,
        captions: &[],
    }
    .render(area, &mut buffer);
    buffer
}

fn look() -> Look {
    Look::new(&crate::script::config_defaults().tui)
}

fn drawn_tree(source: &str, audio_in: bool, width: u16, height: u16) -> String {
    let t = topology(source, audio_in);
    text(&render(&t, 0, Mode::Normal, Rect::new(0, 0, width, height)))
}

fn node(t: &Topology, label: &str) -> usize {
    t.nodes.iter().position(|n| n.label == label).unwrap()
}

/// The cell where `label` starts, searched row by row.
fn at(buffer: &Buffer, label: &str) -> (u16, u16) {
    let shown = text(buffer);
    for (y, line) in shown.lines().enumerate() {
        if let Some(i) = line.find(label) {
            let x = line[..i].chars().count();
            return (u16::try_from(x).unwrap(), u16::try_from(y).unwrap());
        }
    }
    panic!("{label:?} not drawn in\n{shown}");
}

#[test]
fn the_default_scene_draws_one_row_into_the_device() {
    let text = drawn_tree(DEFAULT_SCENE, false, 80, 10);
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[1].contains("┌qwerty┐"), "{text}");
    assert!(lines[2].starts_with(" 1 │      │ ──┬─▶ │"), "{text}");
    assert!(lines[2].contains("│ ─▶ │ │ ─▶ │"), "{text}");
}

#[test]
fn audio_in_draws_a_muted_through() {
    let text = drawn_tree(DEFAULT_SCENE, true, 120, 14);
    let lines: Vec<&str> = text.lines().collect();
    let at = lines.iter().position(|l| l.contains("┌through")).unwrap();
    assert!(lines[at].contains("┌mic┐"), "{text}");
    // the edge on the row inside, muted on its way to the sum
    assert!(lines[at + 1].contains('x'), "{text}");
}

#[test]
fn a_narrow_tree_truncates_labels_then_collapses_monitors() {
    let text = drawn_tree(DEFAULT_SCENE, true, 40, 14);
    assert!(text.contains('…'), "{text}");
    assert!(text.contains("·g·"), "{text}");
}

#[test]
fn any_size_draws_without_panic() {
    for (w, h) in [(0, 0), (1, 1), (10, 2), (200, 60)] {
        drawn_tree(TWO_VOICES_ONE_KEYBOARD, true, w, h);
    }
}

#[test]
fn every_small_size_draws_without_panic() {
    let t = topology(DEFAULT_SCENE, true);
    for width in 0..48 {
        for height in 0..12 {
            // offset, so a widget writing outside its area would panic
            render(&t, 0, Mode::Instrument, Rect::new(3, 2, width, height));
        }
    }
}

#[test]
fn the_header_names_the_columns() {
    let text = drawn_tree(DEFAULT_SCENE, false, 80, 10);
    let header = text.lines().next().unwrap();
    let names: Vec<_> = header.split_whitespace().collect();
    assert_eq!(names, ["in", "voice", "sum", "mix", "out"]);
}

#[test]
fn the_header_names_an_empty_column_too() {
    let text = drawn_tree(NO_FILTER, false, 80, 10);
    let header = text.lines().next().unwrap();
    let names: Vec<_> = header.split_whitespace().collect();
    assert_eq!(names, ["in", "voice", "sum", "mix", "out"]);
    assert!(text.contains("│ │ ────────▶ │"), "{text}");
}

#[test]
fn a_source_joining_from_below_bends_up() {
    let text = drawn_tree(DEFAULT_SCENE, false, 80, 10);
    let lines: Vec<&str> = text.lines().collect();
    let midi = lines.iter().position(|l| l.contains("┌midi┐")).unwrap();
    assert!(lines[midi + 1].trim_end().ends_with("──┘"), "{text}");
}

#[test]
fn a_fork_branches_down_to_the_second_voice() {
    let text = drawn_tree(TWO_VOICES_ONE_KEYBOARD, false, 120, 12);
    assert!(text.contains("──┬─▶"), "{text}");
    assert!(text.contains("└─▶"), "{text}");
    assert!(text.lines().any(|l| l.starts_with(" 2")), "{text}");
}

#[test]
fn a_wide_tree_draws_monitors_under_their_node() {
    let t = topology(DEFAULT_SCENE, false);
    let buffer = render(&t, 0, Mode::Normal, Rect::new(0, 0, 120, 8));
    let (x, y) = at(&buffer, "morph");
    // each monitor after its letter: `g` and the gain, a space, then `o`
    // and the scope's 16 cells
    assert_eq!(buffer[(x, y + 1)].symbol(), "g");
    assert_eq!(buffer[(x + 1, y + 1)].symbol(), "▅");
    assert_eq!(buffer[(x + 3, y + 1)].symbol(), "o");
    assert!(!text(&buffer).contains("·g·"));
}

#[test]
fn full_size_letters_take_the_shortcut_colour_only_in_normal() {
    let t = topology(DEFAULT_SCENE, false);
    let look = look();
    let buffer = render(&t, 0, Mode::Normal, Rect::new(0, 0, 120, 8));
    let (x, y) = at(&buffer, "morph");
    assert_eq!(buffer[(x, y + 1)].fg, look.shortcut);
    assert_eq!(buffer[(x + 3, y + 1)].fg, look.shortcut);
    let buffer = render(&t, 0, Mode::Instrument, Rect::new(0, 0, 120, 8));
    assert_eq!(buffer[(x, y + 1)].symbol(), "g");
    assert_eq!(buffer[(x, y + 1)].fg, Color::Reset);
}

#[test]
fn a_full_size_tuner_draws_its_reading_after_its_letter() {
    let t = topology(DEFAULT_SCENE, true);
    let buffer = render(&t, 0, Mode::Normal, Rect::new(0, 0, 160, 12));
    let (x, y) = at(&buffer, "through");
    // `g`, its cell, a space, `o`, 16 cells, a space, `t`, then the reading
    assert_eq!(buffer[(x + 21, y + 1)].symbol(), "t");
    assert_eq!(buffer[(x + 22, y + 1)].symbol(), "—");
}

#[test]
fn the_focused_label_is_reversed() {
    let t = topology(DEFAULT_SCENE, false);
    let morph = node(&t, "morph");
    let buffer = render(&t, morph, Mode::Normal, Rect::new(0, 0, 80, 6));
    let (x, y) = at(&buffer, "morph");
    assert!(buffer[(x, y)].modifier.contains(Modifier::REVERSED));
    let (x, y) = at(&buffer, "qwerty");
    assert!(!buffer[(x, y)].modifier.contains(Modifier::REVERSED));
}

#[test]
fn instrument_mode_colours_the_focused_label() {
    let t = topology(DEFAULT_SCENE, false);
    let morph = node(&t, "morph");
    let look = look();
    let buffer = render(&t, morph, Mode::Instrument, Rect::new(0, 0, 80, 6));
    let (x, y) = at(&buffer, "morph");
    assert_eq!(buffer[(x, y)].fg, look.instrument);
    let buffer = render(&t, morph, Mode::Normal, Rect::new(0, 0, 80, 6));
    assert_ne!(buffer[(x, y)].fg, look.instrument);
}

#[test]
fn normal_mode_colours_the_focused_label() {
    let t = topology(DEFAULT_SCENE, false);
    let morph = node(&t, "morph");
    let look = look();
    let buffer = render(&t, morph, Mode::Normal, Rect::new(0, 0, 80, 6));
    let (x, y) = at(&buffer, "morph");
    assert_eq!(buffer[(x, y)].fg, look.normal);
    assert!(buffer[(x, y)].modifier.contains(Modifier::REVERSED));
}

#[test]
fn row_numbers_take_the_shortcut_colour_only_in_normal() {
    let t = topology(DEFAULT_SCENE, false);
    let look = look();
    let buffer = render(&t, 0, Mode::Normal, Rect::new(0, 0, 80, 10));
    assert_eq!(buffer[(1, 2)].symbol(), "1");
    assert_eq!(buffer[(1, 2)].fg, look.shortcut);
    let buffer = render(&t, 0, Mode::Instrument, Rect::new(0, 0, 80, 10));
    assert_ne!(buffer[(1, 2)].fg, look.shortcut);
}

#[test]
fn collapsed_badges_take_the_shortcut_colour_in_normal() {
    let t = topology(DEFAULT_SCENE, true);
    let look = look();
    let buffer = render(&t, 0, Mode::Normal, Rect::new(0, 0, 40, 10));
    let (x, y) = at(&buffer, "·g·");
    assert_eq!(buffer[(x + 1, y)].fg, look.shortcut);
}

#[test]
fn each_nodes_area_starts_where_its_label_draws() {
    let t = topology(DEFAULT_SCENE, true);
    let grid = Grid::new(&t);
    let shown = shown(&t);
    let monitors = |_node: usize, monitor: Monitor| Tiny {
        monitor,
        wave: &[],
        amplitudes: &[],
        level: 0.0,
        clipped: false,
        reading: None,
        floors: &FLOORS,
    };
    let look = look();
    let tree = Tree {
        topology: &t,
        grid: &grid,
        focus: 0,
        mode: Mode::Normal,
        shown: &shown,
        monitors: &monitors,
        floors: &FLOORS,
        look: &look,
        captions: &[],
    };
    // off the corner, as the pane's border puts it
    let area = Rect::new(1, 1, 200, 12);
    let areas = tree.areas(area);
    let buffer = render(&t, 0, Mode::Normal, area);
    assert_eq!(areas.len(), t.nodes.len());
    for (node, spot) in t.nodes.iter().zip(&areas) {
        // the label starts one in, after the box's corner
        let (x, y) = at(&buffer, &node.label);
        assert_eq!(
            (spot.x + 1, spot.y),
            (area.x + x, area.y + y),
            "{}",
            node.label
        );
    }
}

/// A full-scale square wave, which a scope draws top to bottom.
const SQUARE: [f32; 32] = {
    let mut wave = [1.0; 32];
    let mut i = 1;
    while i < 32 {
        wave[i] = -1.0;
        i += 2;
    }
    wave
};

/// Each node's area in a `width` by `height` tree, and the tree drawn.
fn boxes(source: &str, audio_in: bool, width: u16, height: u16) -> (Topology, Vec<Rect>, Buffer) {
    let t = topology(source, audio_in);
    let grid = Grid::new(&t);
    let shown = shown(&t);
    let monitors = |_node: usize, monitor: Monitor| Tiny {
        monitor,
        wave: &SQUARE,
        amplitudes: &[],
        level: 0.5,
        clipped: false,
        reading: None,
        floors: &FLOORS,
    };
    let look = look();
    let area = Rect::new(0, 0, width, height);
    let tree = Tree {
        topology: &t,
        grid: &grid,
        focus: 0,
        mode: Mode::Normal,
        shown: &shown,
        monitors: &monitors,
        floors: &FLOORS,
        look: &look,
        captions: &[],
    };
    let areas = tree.areas(area);
    let mut buffer = Buffer::empty(area);
    tree.render(area, &mut buffer);
    (t, areas, buffer)
}

#[test]
fn every_node_is_a_four_row_box_labelled_on_its_top_border() {
    let (t, areas, buffer) = boxes(DEFAULT_SCENE, true, 200, 16);
    for (node, area) in t.nodes.iter().zip(&areas) {
        let (x, y, right) = (area.x, area.y, area.right() - 1);
        assert_eq!(area.height, 4, "{}", node.label);
        let first = node.label.chars().next().unwrap().to_string();
        assert_eq!(buffer[(x, y)].symbol(), "┌", "{}", node.label);
        assert_eq!(buffer[(x + 1, y)].symbol(), first, "{}", node.label);
        assert_eq!(buffer[(right, y)].symbol(), "┐", "{}", node.label);
        assert_eq!(buffer[(x, y + 1)].symbol(), "│", "{}", node.label);
        assert_eq!(buffer[(right, y + 2)].symbol(), "│", "{}", node.label);
        assert_eq!(buffer[(x, y + 3)].symbol(), "└", "{}", node.label);
        assert_eq!(buffer[(right, y + 3)].symbol(), "┘", "{}", node.label);
    }
}

#[test]
fn an_edge_arrives_on_a_boxs_first_inner_row() {
    let (t, areas, buffer) = boxes(DEFAULT_SCENE, false, 200, 16);
    let morph = areas[node(&t, "morph")];
    assert_eq!(buffer[(morph.x - 2, morph.y + 1)].symbol(), "▶");
}

#[test]
fn scope_and_spectrum_draw_two_rows_inside_the_box() {
    let (t, areas, buffer) = boxes(DEFAULT_SCENE, false, 200, 16);
    let out = areas[node(&t, "test device")];
    // after the gain's letter and its cell, and a space
    let (x, y) = (out.x + 4, out.y + 1);
    assert_eq!(buffer[(out.x + 1, y)].symbol(), "g");
    assert_eq!(buffer[(x, y)].symbol(), "o");
    // the scope's braille fills both inner rows after its letter
    for row in [y, y + 1] {
        let cell = buffer[(x + 1, row)].symbol().chars().next().unwrap();
        assert!(('\u{2800}'..='\u{28ff}').contains(&cell), "{row}: {cell:?}");
    }
    let spectrum = x + 1 + FLOORS[Monitor::Scope as usize].0 + 1;
    assert_eq!(buffer[(spectrum, y)].symbol(), "s");
    assert_eq!(buffer[(x, y + 2)].symbol(), "─");
}

#[test]
fn a_collapsed_monitor_shows_only_its_letter_inside_the_box() {
    let (t, areas, buffer) = boxes(DEFAULT_SCENE, false, 80, 16);
    let out = areas[node(&t, "test device")];
    let row: String = (out.x + 1..out.right() - 1)
        .map(|x| buffer[(x, out.y + 1)].symbol())
        .collect();
    assert!(row.starts_with("·g·o·s·"), "{row:?}");
}

#[test]
fn a_row_number_sits_on_its_line_of_edges() {
    let (t, areas, buffer) = boxes(DEFAULT_SCENE, false, 200, 16);
    let morph = areas[node(&t, "morph")];
    assert_eq!(buffer[(1, morph.y + 1)].symbol(), "1");
}

#[test]
fn a_caption_draws_on_its_boxs_bottom_border_and_widens_it() {
    let t = topology(DEFAULT_SCENE, false);
    let grid = Grid::new(&t);
    let shown = shown(&t);
    let monitors = |_node: usize, monitor: Monitor| Tiny {
        monitor,
        wave: &[],
        amplitudes: &[],
        level: 0.0,
        clipped: false,
        reading: None,
        floors: &FLOORS,
    };
    let look = look();
    let mut captions = vec![String::new(); t.nodes.len()];
    let keyboard = node(&t, "qwerty");
    captions[keyboard] = "oct +1 a".to_string();
    let tree = Tree {
        topology: &t,
        grid: &grid,
        focus: 0,
        mode: Mode::Normal,
        shown: &shown,
        monitors: &monitors,
        floors: &FLOORS,
        look: &look,
        captions: &captions,
    };
    let area = Rect::new(0, 0, 200, 16);
    let at = tree.areas(area)[keyboard];
    let mut buffer = Buffer::empty(area);
    tree.render(area, &mut buffer);
    assert_eq!(at.width, 10);
    let drawn: String = (at.x + 1..at.right() - 1)
        .map(|x| buffer[(x, at.y + 3)].symbol())
        .collect();
    assert_eq!(drawn, captions[keyboard]);
}
