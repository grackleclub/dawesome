//! The players both benches measure, from a Lua fixture's chord:
//! - `player`: the chord as a sequence, sustaining, played past every
//!   attack and decay so each callback after costs the same
//! - `live`: the chord's instrument fed from a ring, as the TUI's is, with
//!   one note released and one started before every callback
//! - `tapped`: `live` with the TUI's tees, drained after every callback
//! - `effected`: `player`, unfiltered, through a Lua effect
//!
//! A file under a folder, not `benches/*.rs`, so Cargo does not build it as
//! a bench of its own.

use std::path::Path;

use dawesome::audio::bench::{fill, live as live_player};
use dawesome::audio::{tee, Feed, Link, Player, Tee};
use dawesome::script;
use dawesome::spec::{Event, Scene};

pub(crate) const RATE: u32 = 48_000;
const RATE_HZ: f32 = 48_000.0;
// a common callback size
pub(crate) const FRAMES: usize = 512;
pub(crate) const CHANNELS: usize = 2;
// two seconds: past every note-on, attack, and decay
const WARM_UP: usize = 2 * RATE as usize / FRAMES;

fn fixture(voices: usize) -> Scene {
    let fixture = format!("tests/lua/bench/voices_{voices}.lua");
    script::load(
        Path::new(&fixture),
        RATE,
        None,
        &dawesome::script::built_in_config().unwrap(),
    )
    .expect("bench fixture loads")
}

pub(crate) fn player(voices: usize, filtered: bool) -> Player {
    let scene = fixture(voices);
    let effects = if filtered { scene.effects } else { Vec::new() };
    let effects = script::links(effects, RATE_HZ).expect("bench effects build");
    let mut player = Player::new(Feed::Timeline(scene.timeline), scene.freqs, RATE_HZ)
        .with_effects(effects, UNBOUNDED);

    let mut out = buffer();
    for _ in 0..WARM_UP {
        fill(&mut out, CHANNELS, &mut player);
    }
    player
}

/// `player`, unfiltered, through the Lua effect `tests/lua/live/{name}.lua`.
pub(crate) fn effected(voices: usize, name: &str) -> Player {
    let scene = fixture(voices);
    let path = format!("tests/lua/live/{name}.lua");
    let source = std::fs::read_to_string(&path).expect("bench effect reads");
    let effect = script::effect(&source, name, RATE_HZ).expect("bench effect builds");
    let mut player = Player::new(Feed::Timeline(scene.timeline), scene.freqs, RATE_HZ)
        .with_effects(vec![Link::Custom(effect)], UNBOUNDED);

    let mut out = buffer();
    for _ in 0..WARM_UP {
        fill(&mut out, CHANNELS, &mut player);
    }
    player
}

// Valgrind runs a callback many times slower, and a bench measures the
// effect's cost, not where a budget would cut it
const UNBOUNDED: std::time::Duration = std::time::Duration::from_secs(3600);

/// A live player holding `voices` notes, and the keys that feed it. Warmed
/// up with a step before every callback, so every voice is busy and each
/// note started steals one.
pub(crate) fn live(voices: usize) -> (Player, Keys) {
    let scene = fixture(voices);
    let (feed, events) = rtrb::RingBuffer::new(QUEUE);
    let mut player = live_player(scene.timeline.instruments, scene.freqs, events, RATE_HZ);
    let mut keys = Keys {
        feed,
        voices,
        next: 0,
    };
    for i in 0..voices {
        keys.press(note(i));
    }

    let mut out = buffer();
    for _ in 0..WARM_UP {
        keys.step();
        fill(&mut out, CHANNELS, &mut player);
    }
    (player, keys)
}

/// `live` with an output tee and a tee per pool, as the TUI plays.
pub(crate) fn tapped(voices: usize) -> (Player, Keys, Vec<Tee>) {
    let scene = fixture(voices);
    let pools = scene.timeline.instruments.len();
    let (feed, events) = rtrb::RingBuffer::new(QUEUE);
    let (output, output_tee) = tee(TEE_FRAMES, CHANNELS);
    let (pool_txs, mut tees): (Vec<_>, Vec<_>) = (0..pools).map(|_| tee(TEE_FRAMES, 1)).unzip();
    tees.push(output_tee);
    let mut player = live_player(scene.timeline.instruments, scene.freqs, events, RATE_HZ)
        .with_output_tee(output)
        .with_pool_tees(pool_txs);
    let mut keys = Keys {
        feed,
        voices,
        next: 0,
    };
    for i in 0..voices {
        keys.press(note(i));
    }

    let mut out = buffer();
    for _ in 0..WARM_UP {
        keys.step();
        fill(&mut out, CHANNELS, &mut player);
        drain(&mut tees);
    }
    (player, keys, tees)
}

pub(crate) fn drain(tees: &mut [Tee]) {
    for tee in tees {
        let slots = tee.samples.slots();
        if let Ok(chunk) = tee.samples.read_chunk(slots) {
            chunk.commit_all();
        }
    }
}

// a few callbacks, so one callback never fills it
const TEE_FRAMES: usize = 4 * FRAMES;

// the default `queue` in settings.lua; the next callback reads every step's
// events, so few are ever waiting
const QUEUE: usize = 256;
// notes the keys move through: wider than the most voices, so the notes
// held are always distinct
const SPAN: usize = 48;
const LOWEST: u8 = 37;

fn note(i: usize) -> u8 {
    LOWEST + (i % SPAN) as u8
}

/// Holds `voices` neighbouring notes and moves up one note a step.
pub(crate) struct Keys {
    feed: rtrb::Producer<Event>,
    voices: usize,
    next: usize,
}

impl Keys {
    /// Releases the lowest held note and starts the one above the highest.
    pub(crate) fn step(&mut self) {
        self.push(Event::NoteOff {
            instrument: 0,
            note: note(self.next),
        });
        self.press(note(self.next + self.voices));
        self.next = (self.next + 1) % SPAN;
    }

    fn press(&mut self, note: u8) {
        self.push(Event::NoteOn {
            instrument: 0,
            note,
            velocity: 100,
            root: None,
        });
    }

    fn push(&mut self, event: Event) {
        self.feed.push(event).expect("the bench ring has room");
    }
}

/// One callback's worth of interleaved frames.
pub(crate) fn buffer() -> Vec<f32> {
    vec![0.0; FRAMES * CHANNELS]
}
