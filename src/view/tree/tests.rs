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
    let text = drawn_tree(DEFAULT_SCENE, false, 80, 6);
    assert!(text.contains("qwerty ──┬─▶ morph"), "{text}");
    assert!(text.contains("Σ ─▶ lowpass"), "{text}");
    assert!(text.lines().nth(1).unwrap().starts_with(" 1"), "{text}");
}

#[test]
fn audio_in_draws_a_muted_through() {
    let text = drawn_tree(DEFAULT_SCENE, true, 80, 10);
    assert!(text.contains("mic ─"), "{text}");
    assert!(text.contains("through"), "{text}");
    assert!(
        text.lines()
            .any(|l| l.contains("through") && l.contains('x')),
        "{text}"
    );
}

#[test]
fn a_narrow_tree_truncates_labels_then_collapses_monitors() {
    let text = drawn_tree(DEFAULT_SCENE, true, 40, 10);
    assert!(text.contains('…'), "{text}");
    assert!(text.contains("·o·"), "{text}");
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
    let text = drawn_tree(DEFAULT_SCENE, false, 80, 6);
    let header = text.lines().next().unwrap();
    let names: Vec<_> = header.split_whitespace().collect();
    assert_eq!(names, ["in", "voice", "sum", "mix", "out"]);
}

#[test]
fn the_header_names_an_empty_column_too() {
    let text = drawn_tree(NO_FILTER, false, 80, 6);
    let header = text.lines().next().unwrap();
    let names: Vec<_> = header.split_whitespace().collect();
    assert_eq!(names, ["in", "voice", "sum", "mix", "out"]);
    assert!(text.contains("Σ ─"), "{text}");
}

#[test]
fn a_source_joining_from_below_bends_up() {
    let text = drawn_tree(DEFAULT_SCENE, false, 80, 6);
    let midi = text.lines().find(|l| l.contains("midi")).unwrap();
    assert!(midi.trim_end().ends_with("──┘"), "{text}");
}

#[test]
fn a_fork_branches_down_to_the_second_voice() {
    let text = drawn_tree(TWO_VOICES_ONE_KEYBOARD, false, 120, 10);
    assert!(text.contains("──┬─▶"), "{text}");
    assert!(text.contains("└─▶"), "{text}");
    assert!(text.lines().any(|l| l.starts_with(" 2")), "{text}");
}

#[test]
fn a_wide_tree_draws_monitors_under_their_node() {
    let t = topology(DEFAULT_SCENE, false);
    let buffer = render(&t, 0, Mode::Normal, Rect::new(0, 0, 120, 8));
    let (x, y) = at(&buffer, "morph");
    // each monitor after its letter: `o`, the scope's 16 cells, a space,
    // then `g` and the gain
    assert_eq!(buffer[(x, y + 1)].symbol(), "o");
    assert_eq!(buffer[(x + 18, y + 1)].symbol(), "g");
    assert_eq!(buffer[(x + 19, y + 1)].symbol(), "▅");
    assert!(!text(&buffer).contains("·o·"));
}

#[test]
fn full_size_letters_take_the_shortcut_colour_only_in_normal() {
    let t = topology(DEFAULT_SCENE, false);
    let look = look();
    let buffer = render(&t, 0, Mode::Normal, Rect::new(0, 0, 120, 8));
    let (x, y) = at(&buffer, "morph");
    assert_eq!(buffer[(x, y + 1)].fg, look.shortcut);
    assert_eq!(buffer[(x + 18, y + 1)].fg, look.shortcut);
    let buffer = render(&t, 0, Mode::Instrument, Rect::new(0, 0, 120, 8));
    assert_eq!(buffer[(x, y + 1)].symbol(), "o");
    assert_eq!(buffer[(x, y + 1)].fg, Color::Reset);
}

#[test]
fn a_full_size_tuner_draws_its_reading_after_its_letter() {
    let t = topology(DEFAULT_SCENE, true);
    let buffer = render(&t, 0, Mode::Normal, Rect::new(0, 0, 160, 12));
    let (x, y) = at(&buffer, "through");
    // `o`, 16 cells, a space, `t`, then the reading
    assert_eq!(buffer[(x + 18, y + 1)].symbol(), "t");
    assert_eq!(buffer[(x + 19, y + 1)].symbol(), "—");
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
    let buffer = render(&t, 0, Mode::Normal, Rect::new(0, 0, 80, 6));
    assert_eq!(buffer[(1, 1)].symbol(), "1");
    assert_eq!(buffer[(1, 1)].fg, look.shortcut);
    let buffer = render(&t, 0, Mode::Instrument, Rect::new(0, 0, 80, 6));
    assert_ne!(buffer[(1, 1)].fg, look.shortcut);
}

#[test]
fn collapsed_badges_take_the_shortcut_colour_in_normal() {
    let t = topology(DEFAULT_SCENE, true);
    let look = look();
    let buffer = render(&t, 0, Mode::Normal, Rect::new(0, 0, 40, 10));
    let (x, y) = at(&buffer, "·o·");
    assert_eq!(buffer[(x + 1, y)].fg, look.shortcut);
}

#[test]
fn the_height_is_every_line_and_its_monitors_under_the_header() {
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
    let tree = Tree {
        topology: &t,
        grid: &grid,
        focus: 0,
        mode: Mode::Normal,
        shown: &shown,
        monitors: &monitors,
        floors: &FLOORS,
        look: &look,
    };
    // the header, the keyboard's line and its voice's two-row monitors,
    // then midi
    assert_eq!(tree.height(120), 5);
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
    };
    // off the corner, as the pane's border puts it
    let area = Rect::new(1, 1, 200, 12);
    let areas = tree.areas(area);
    let buffer = render(&t, 0, Mode::Normal, area);
    assert_eq!(areas.len(), t.nodes.len());
    for (node, spot) in t.nodes.iter().zip(&areas) {
        let (x, y) = at(&buffer, &node.label);
        assert_eq!((spot.x, spot.y), (area.x + x, area.y + y), "{}", node.label);
        assert!(spot.width >= 1);
    }
    // a tapped node's monitors sit under its label, inside its area
    let out = areas[node(&t, "test device")];
    assert!(out.height > 1);
}
