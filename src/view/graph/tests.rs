//! Most tests here read what the graph decided: `Laid`'s boxes, routes,
//! marks and numbers. `drawn` snapshots the characters, and `color` checks
//! what a color means at a cell `Laid` names.

use ratatui::style::Color;

use super::*;
use crate::graph::{Role, Streams};
use crate::script::load_source;
use crate::view::monitor::Tiny;

mod boxes;
mod color;
mod drawn;
mod fit;
mod marks;
mod numbers;
mod routes;
mod taps;

const ONE_VOICE: &str = include_str!("../../../tests/lua/cases/one_voice_one_keyboard.lua");

/// One keyboard forks to two voices.
const TWO_VOICES: &str = include_str!("../../../tests/lua/cases/a_named_voice_and_another.lua");

/// Two voices bend into the sum, and a second source joins the first voice
/// from below.
const MORPH_AND_LEAD: &str = include_str!("../../../tests/lua/cases/morph_and_lead.lua");

/// Every kind of node, the filter included.
const FILTERED_VOICE: &str =
    include_str!("../../../tests/lua/cases/keyboard_and_midi_into_a_filtered_voice.lua");

const LONG_NAME: &str =
    include_str!("../../../tests/lua/cases/a_voice_named_wider_than_its_monitors.lua");

const MUTE: &str = "m";

/// Room for any test scene whole.
const WIDE: Rect = Rect::new(0, 0, 240, 60);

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

/// A scene and everything a `Graph` borrows to lay it out. A test changes
/// the fields it is about, then asks for the [`Case::graph`].
struct Case {
    topology: Topology,
    grid: Grid,
    /// every monitor on each tapped node
    shown: Vec<[bool; Monitor::COUNT]>,
    tinies: Vec<Tinies<'static>>,
    /// none
    bodies: Vec<Vec<Row>>,
    /// nothing
    muted: Vec<bool>,
    look: Look,
}

impl Case {
    fn new(source: &str, audio_in: bool) -> Case {
        let scene = load_source(source, "test", 48000).unwrap();
        let streams = Streams {
            output: 0,
            input: audio_in.then_some(1),
            pools: (0..scene.reports.len()).map(|i| 2 + i).collect(),
        };
        let topology = Topology::new(&scene, audio_in, "test device", &streams);
        let nodes = topology.nodes.len();
        Case {
            grid: Grid::new(&topology),
            shown: (topology.nodes.iter())
                .map(|node| [node.stream.is_some(); Monitor::COUNT])
                .collect(),
            tinies: vec![TINIES; nodes],
            bodies: vec![Vec::new(); nodes],
            muted: vec![false; nodes],
            look: Look::new(&crate::script::config_defaults().tui),
            topology,
        }
    }

    /// Unfocused, in `NAVIGATE`, no monitor keys bound.
    fn graph(&self) -> Graph<'_> {
        Graph {
            topology: &self.topology,
            grid: &self.grid,
            focus: None,
            mode: Mode::Navigate,
            shown: &self.shown,
            monitors: &self.tinies,
            look: &self.look,
            keys: &[None; Monitor::COUNT],
            bodies: &self.bodies,
            overflows: &[],
            words: None,
            muted: &self.muted,
            mute: MUTE,
        }
    }

    fn laid(&self, area: Rect) -> Laid<'_> {
        self.graph().laid(area)
    }

    /// The first node playing `role`.
    fn node(&self, role: Role) -> usize {
        (self.topology.nodes.iter())
            .position(|node| node.role == role)
            .unwrap()
    }

    /// Shows only `monitors` on each tapped node.
    fn show(&mut self, monitors: &[Monitor]) {
        for (shown, node) in self.shown.iter_mut().zip(&self.topology.nodes) {
            *shown = [false; Monitor::COUNT];
            for &monitor in monitors.iter().filter(|_| node.stream.is_some()) {
                shown[monitor as usize] = true;
            }
        }
    }

    fn mute(&mut self, role: Role) {
        let node = self.node(role);
        self.muted[node] = true;
    }

    fn chars(&self, node: usize) -> usize {
        self.topology.nodes[node].label.chars().count()
    }
}

/// Every test scene, with audio in and without.
fn cases() -> Vec<Case> {
    [
        ONE_VOICE,
        TWO_VOICES,
        MORPH_AND_LEAD,
        FILTERED_VOICE,
        LONG_NAME,
    ]
    .into_iter()
    .flat_map(|source| [false, true].map(|audio_in| Case::new(source, audio_in)))
    .collect()
}

/// `graph` drawn as `laid` placed it, in a buffer no larger than its
/// area, so a write outside it panics.
fn draw(graph: &Graph, laid: &Laid) -> (Buffer, Placed) {
    let mut buffer = Buffer::empty(laid.area);
    let placed = graph.draw(laid, &mut buffer);
    (buffer, placed)
}
