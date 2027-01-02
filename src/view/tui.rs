//! A `Screen` that drives one `Session` after another and draws each.

use std::io::Stdout;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::Thread;
use std::time::{Duration, Instant};

use anyhow::Context;
use crossterm::event::{self, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Flex, Layout, Rect, Spacing};
use ratatui::style::{Color, Modifier, Style};
use ratatui::symbols::merge::MergeStrategy;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Gauge, Padding, Paragraph};
use ratatui::{Frame, Terminal};

use crate::audio::{Faults, Snapshot, Stats};
use crate::graph::{Grid, Monitor, Role, Topology};
use crate::input::keyboard::{Action, Gating, Kind, Stroke};
use crate::log::queue::{Counts, Event, Queue};
use crate::session::{
    Focus, Glance, Input, Jump, Latency, Menu, Mode, Msg, Overlay, Scroll, Session, Shown, Sources,
    Split, Spread, Target, Timing, Window,
};
use crate::spec::{
    Budget, FilterReport, Freqs, Key, Keymap, Names, Severity, StreamName, TuiConfig,
};

use self::log::Log;
use super::fft::{Plan, Transform};
use super::graph::Graph;
use super::look::{own_ink, Look};
use super::meter::{self, Meter, PeakHistory};
use super::monitor::{finite, Tinies, Tiny};
use super::node::{Node, Row, Words};
use super::widgets::scope::Scope;

mod draw;
mod footer;
mod help;
mod keys;
mod latency;
mod log_pane;
mod meters;
mod strip;
mod taps;
mod title;
mod tuner;

use self::draw::{draw, pane, Boxes, View};
use self::footer::{Footer, Latest};
use self::keys::stroke;
use self::latency::{latency_rows, stages, Floor, Scale, Stage};
use self::log_pane::{log_section, scroll_log};
use self::meters::{bar, peak};
use self::taps::{taps, Tap};
use self::title::keyed;

/// the header, five stages, the floor, and cpu's axis and bar
const LATENCY_ROWS: u16 = 9;
const STAGE_WIDTH: u16 = 7;
const NUMBER_WIDTH: u16 = 7;
/// Below this the bar keeps only the p99 column; below the next, only
/// numbers.
const LATENCY_FULL: u16 = 60;
const LATENCY_BAR: u16 = 40;
/// Glances the input thread can hand over before the view takes them.
const GLANCES: usize = 4;
/// Keys taken from the terminal per read; any more wait for the next.
const KEYS: usize = 64;

/// How a session's view ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Exit {
    Quit,
    /// the player chose this scene from the menu
    Scene(usize),
}

/// The terminal and the log pane, kept while one session after another
/// plays in them, so switching scenes keeps the screen and the log up.
pub struct Screen {
    terminal: Terminal<CrosstermBackend<Stdout>>,
    log: Log,
    /// `None` when nothing feeds the log pane but the scene
    queue: Option<Queue>,
    notice: Option<&'static str>,
    /// whether the terminal draws `#rrggbb` as given
    truecolor: bool,
    /// restores the terminal on every way out, a panic included
    _restore: crate::terminal::Guard,
}

impl Screen {
    /// Take over the terminal. `notice` is a line about the config, shown
    /// in the footer until something newer.
    pub fn enter(
        gating: Gating,
        config: &TuiConfig,
        notice: Option<&'static str>,
        queue: Option<Queue>,
        least: Severity,
    ) -> anyhow::Result<Self> {
        crate::terminal::require()?;
        // built before enter(), so a failure here needs no teardown.
        // backend goes straight over stdout rather than through ratatui::init()
        let backend = CrosstermBackend::new(std::io::stdout());
        let terminal = Terminal::new(backend).context("building terminal")?;
        let restore = crate::terminal::enter(gating)?;
        let colorterm = std::env::var(crate::env::COLORTERM).ok();
        let truecolor = super::look::depth(config, colorterm.as_deref());
        Ok(Self {
            terminal,
            log: Log::new(config.log_rows.into(), config.log_history, least),
            queue,
            notice,
            truecolor,
            _restore: restore,
        })
    }

    /// An error in the log pane, from `target`.
    pub fn error(&mut self, target: &str, message: String) {
        self.log.push(Event {
            severity: Severity::Error,
            target: target.to_string(),
            message,
            fields: Vec::new(),
            timestamp: crate::log::queue::timestamp(),
        });
    }

    /// Draw `session` and feed it keys until the player quits or chooses
    /// another scene.
    pub fn play(&mut self, session: &mut Session, config: &TuiConfig) -> anyhow::Result<Exit> {
        // the view's own copies of what never changes while playing,
        // so the draw loop shares nothing with the input thread but the ring
        let model = session.model();
        let still = Still {
            keymap: model.keyboard.keymap().clone(),
            freqs: model.freqs.clone(),
            names: model.names.clone(),
            glance: model.glance(),
            notice: self.notice,
            look: match self.truecolor {
                true => Look::new(config),
                false => Look::new(config).approximated(),
            },
            hits: Hits::new(model.topology.nodes.len()),
            boxes: {
                let mut boxes = Boxes::new(&model.topology);
                boxes.listen(&model.topology, &session.listening, config.midi_notes);
                boxes
            },
            pressed: std::sync::Arc::clone(&session.pressed),
            topology: model.topology.clone(),
            grid: model.grid.clone(),
            shown: model.shown.clone(),
            scene: session.scenes.label.clone(),
            scenes: session.scenes.names.clone(),
            device: session.device.clone(),
            audio_in: session.audio_in,
            stream_window: session.stream_window,
        };
        let timestamp = crate::log::queue::timestamp();
        for (severity, text) in &session.diagnostics {
            self.log.push(Event {
                severity: *severity,
                target: "script".to_string(),
                message: text.clone(),
                fields: Vec::new(),
                timestamp: timestamp.clone(),
            });
        }
        let Split {
            input,
            timing,
            stats,
            faults,
            sources,
        } = session.split();
        let lent = Lent {
            stats,
            timing,
            faults,
            sources,
            log: &mut self.log,
            queue: &mut self.queue,
        };

        // a ring rather than a lock on the keyboard: a push never waits, so a
        // key is never held up behind a draw, and the view only ever needs the
        // latest copy. unpark wakes the view to draw it at once.
        let (tx, rx) = rtrb::RingBuffer::new(GLANCES);
        let view = std::thread::current();
        let done = AtomicBool::new(false);
        let terminal = &mut self.terminal;
        std::thread::scope(|scope| {
            let reader = std::thread::Builder::new()
                .name("input".into())
                .spawn_scoped(scope, || {
                    let read = read(
                        input,
                        &mut Console,
                        config.poll,
                        &done,
                        tx,
                        &view,
                        &still.hits,
                    );
                    view.unpark();
                    read
                })
                .context("spawning input thread")?;
            let drawn = drive(terminal, lent, &still, rx, config);
            done.store(true, Ordering::Relaxed);
            let read = reader
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
            drawn.and(read)
        })?;
        Ok(match session.chosen() {
            Some(index) => Exit::Scene(index),
            None => Exit::Quit,
        })
    }
}

/// One thing the input thread reads.
#[derive(Clone, Copy, Debug)]
enum Read {
    Key(KeyEvent),
    /// lines toward older log events, at the pointer's cell
    Wheel {
        lines: i64,
        column: u16,
        row: u16,
    },
    Click {
        column: u16,
        row: u16,
    },
}

/// The cells `spans[range]` take in a line drawn from `area`'s left.
fn spans_at(area: Rect, spans: &[Span], range: std::ops::Range<usize>) -> Rect {
    let before: usize = spans[..range.start].iter().map(Span::width).sum();
    let wide: usize = spans[range].iter().map(Span::width).sum();
    let size = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
    let x = area.x.saturating_add(size(before));
    let right = x.saturating_add(size(wide)).min(area.right());
    match x < right && area.height > 0 {
        true => Rect::new(x, area.y, right - x, 1),
        false => Rect::default(),
    }
}

/// Where the view last drew the log section, divider included, for the
/// input thread to tell whether the wheel turned over it.
#[derive(Debug, Default)]
struct Area(AtomicU64);

impl Area {
    fn set(&self, area: Rect) {
        let packed = [area.x, area.y, area.width, area.height]
            .into_iter()
            .fold(0, |packed, part| packed << 16 | u64::from(part));
        self.0.store(packed, Ordering::Relaxed);
    }

    fn rect(&self) -> Rect {
        let packed = self.0.load(Ordering::Relaxed);
        let part = |at: u32| (packed >> (48 - 16 * at)) as u16;
        Rect::new(part(0), part(1), part(2), part(3))
    }

    fn contains(&self, column: u16, row: u16) -> bool {
        let area = self.rect();
        area.contains(ratatui::layout::Position::new(column, row))
    }
}

/// Where the view last drew what a click or the wheel can land on, read
/// by the input thread.
#[derive(Debug, Default)]
struct Hits {
    /// divider included
    log: Area,
    /// border included
    graph: Area,
    nodes: Box<[Area]>,
    /// the scene box, which opens and closes the menu
    bar: Area,
    /// the scene menu, borders included; empty while it is shut
    menu: Area,
    /// the scene the open menu lists first, as drawn
    menu_first: AtomicU64,
    /// the help box, borders included; empty while it is shut
    help: Area,
    /// the body lines the open help box shows, and has, as drawn
    help_rows: AtomicU64,
    help_lines: AtomicU64,
    keys: [Area; SLOTS],
    /// each row number, from 1
    rows: [Area; 9],
}

/// Each thing on screen that names a key, or answers the quit prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Enter,
    Zoom,
    Mute,
    Tab,
    Diagnostics,
    Verbosity,
    FooterWarn,
    FooterError,
    WarnMessage,
    ErrorMessage,
    LogWarn,
    LogError,
    /// by `Monitor as usize`
    Oscilloscope,
    Spectrum,
    Peak,
    PeakHistory,
    Tuner,
    Yes,
    No,
    Help,
    /// help's own close hint
    HelpClose,
    /// help's quit hint
    HelpQuit,
    /// the diagnostics pane's title
    DiagnosticsTitle,
}

const SLOTS: usize = 23;

impl Slot {
    fn title(monitor: Monitor) -> Self {
        match monitor {
            Monitor::Oscilloscope => Self::Oscilloscope,
            Monitor::Spectrum => Self::Spectrum,
            Monitor::Peak => Self::Peak,
            Monitor::PeakHistory => Self::PeakHistory,
            Monitor::Tuner => Self::Tuner,
        }
    }

    fn target(self) -> Target {
        match self {
            Self::Enter | Self::Tab => Target::Mode,
            Self::Zoom => Target::Word(Action::Zoom),
            Self::Mute => Target::Word(Action::Mute),
            Self::Diagnostics | Self::DiagnosticsTitle => Target::Word(Action::Diagnostics),
            Self::Verbosity => Target::Word(Action::Verbosity),
            Self::FooterWarn | Self::LogWarn | Self::WarnMessage => Target::Count(Severity::Warn),
            Self::FooterError | Self::LogError | Self::ErrorMessage => {
                Target::Count(Severity::Error)
            }
            Self::Oscilloscope => Target::Word(Action::Toggle(Monitor::Oscilloscope)),
            Self::Spectrum => Target::Word(Action::Toggle(Monitor::Spectrum)),
            Self::Peak => Target::Word(Action::Toggle(Monitor::Peak)),
            Self::PeakHistory => Target::Word(Action::Toggle(Monitor::PeakHistory)),
            Self::Tuner => Target::Word(Action::Toggle(Monitor::Tuner)),
            Self::Yes => Target::Answer(true),
            Self::No => Target::Answer(false),
            Self::Help | Self::HelpClose => Target::Help,
            Self::HelpQuit => Target::Quit,
        }
    }
}

/// In the order `Hits::keys` holds them.
const ALL_SLOTS: [Slot; SLOTS] = [
    Slot::Enter,
    Slot::Zoom,
    Slot::Mute,
    Slot::Tab,
    Slot::Diagnostics,
    Slot::Verbosity,
    Slot::FooterWarn,
    Slot::FooterError,
    Slot::WarnMessage,
    Slot::ErrorMessage,
    Slot::LogWarn,
    Slot::LogError,
    Slot::Oscilloscope,
    Slot::Spectrum,
    Slot::Peak,
    Slot::PeakHistory,
    Slot::Tuner,
    Slot::Yes,
    Slot::No,
    Slot::Help,
    Slot::HelpClose,
    Slot::HelpQuit,
    Slot::DiagnosticsTitle,
];

impl Hits {
    fn new(nodes: usize) -> Self {
        Self {
            log: Area::default(),
            graph: Area::default(),
            nodes: (0..nodes).map(|_| Area::default()).collect(),
            bar: Area::default(),
            menu: Area::default(),
            menu_first: AtomicU64::new(0),
            help_rows: AtomicU64::new(0),
            help_lines: AtomicU64::new(0),
            help: Area::default(),
            keys: Default::default(),
            rows: Default::default(),
        }
    }

    /// The scenes the open menu shows; 0 while it is shut.
    fn menu_rows(&self) -> usize {
        usize::from(pane().inner(self.menu.rect()).height)
    }

    /// Empty when not drawn this frame.
    fn key(&self, slot: Slot) -> &Area {
        &self.keys[slot as usize]
    }

    fn clear_keys(&self) {
        for key in self.keys.iter().chain(&self.rows) {
            key.set(Rect::default());
        }
    }

    /// What the wheel scrolls at a cell: open help (`Help` over its box,
    /// `Off` beside it), else the log, else nothing (`Blank`).
    fn wheel(&self, column: u16, row: u16) -> Target {
        let at = ratatui::layout::Position::new(column, row);
        let help = self.help.rect();
        if !help.is_empty() {
            return match help.contains(at) {
                true => Target::Help,
                false => Target::Off,
            };
        }
        match (
            self.menu.rect().contains(at),
            self.log.contains(column, row),
        ) {
            (false, true) => Target::Log,
            _ => Target::Blank,
        }
    }

    /// Topmost first: the open menu, what names a key, the scene box, a
    /// node, the log, then the graph's pane.
    fn target(&self, column: u16, row: u16) -> Target {
        let at = ratatui::layout::Position::new(column, row);
        let menu = self.menu.rect();
        if menu.contains(at) {
            let inner = pane().inner(menu);
            return match inner.contains(at) {
                true => {
                    let first = self.menu_first.load(Ordering::Relaxed) as usize;
                    Target::Scene(first + usize::from(row - inner.y))
                }
                false => Target::Menu,
            };
        }
        // open help closes from its hints or off its box, asks to quit
        // from its quit hint, and nothing under it takes a click
        let help = self.help.rect();
        if !help.is_empty() {
            let hint = [Slot::HelpQuit, Slot::HelpClose, Slot::Help]
                .into_iter()
                .find(|&slot| self.key(slot).contains(column, row));
            return match (hint, help.contains(at)) {
                (Some(slot), _) => slot.target(),
                (None, true) => Target::Blank,
                (None, false) => Target::Off,
            };
        }
        // the prompt's answers lie over everything else
        let slots = [Slot::Yes, Slot::No].into_iter().chain(ALL_SLOTS);
        if let Some(slot) = slots
            .into_iter()
            .find(|&slot| self.key(slot).contains(column, row))
        {
            return slot.target();
        }
        if let Some(i) = self.rows.iter().position(|at| at.contains(column, row)) {
            return Target::Word(Action::Row(i + 1));
        }
        if self.bar.contains(column, row) {
            return Target::Bar;
        }
        let node = self
            .nodes
            .iter()
            .position(|node| node.contains(column, row));
        match node {
            Some(node) => Target::Node(node),
            None if self.log.contains(column, row) => Target::Log,
            None if self.graph.contains(column, row) => Target::Graph,
            None => Target::Blank,
        }
    }
}

/// Where the input thread's keys and wheel come from.
trait Source {
    /// Wait up to `wait` for input, then append what is already queued,
    /// each with when it was read, while `out` has spare capacity. An error
    /// ends the session: a terminal that failed once is not retried.
    fn reads(&mut self, wait: Duration, out: &mut Vec<(Read, Instant)>) -> anyhow::Result<()>;
}

/// The terminal, through crossterm.
struct Console;

impl Source for Console {
    fn reads(&mut self, wait: Duration, out: &mut Vec<(Read, Instant)>) -> anyhow::Result<()> {
        if !event::poll(wait).context("polling terminal")? {
            return Ok(());
        }
        while out.len() < out.capacity()
            && event::poll(Duration::ZERO).context("polling terminal")?
        {
            let read = match event::read().context("reading input")? {
                event::Event::Key(key) => Read::Key(key),
                event::Event::Mouse(mouse) => {
                    let (column, row) = (mouse.column, mouse.row);
                    let lines = match mouse.kind {
                        event::MouseEventKind::ScrollUp => 1,
                        event::MouseEventKind::ScrollDown => -1,
                        event::MouseEventKind::Down(event::MouseButton::Left) => {
                            out.push((Read::Click { column, row }, Instant::now()));
                            continue;
                        }
                        _ => continue,
                    };
                    Read::Wheel { lines, column, row }
                }
                _ => continue,
            };
            out.push((read, Instant::now()));
        }
        Ok(())
    }
}

/// Read keys as they arrive and push their notes to the ring at once, then
/// hand the view a fresh `Glance` whenever one changed, waking `view`.
fn read(
    input: &mut Input,
    source: &mut impl Source,
    poll: Duration,
    done: &AtomicBool,
    mut tx: rtrb::Producer<Glance>,
    view: &Thread,
    hits: &Hits,
) -> anyhow::Result<()> {
    let mut shown = input.model().glance();
    let mut keys = Vec::with_capacity(KEYS);
    loop {
        // SIGTERM and SIGHUP only set a flag; leaving here restores the
        // terminal through the same path as the quit key
        if crate::terminal::interrupted() || done.load(Ordering::Relaxed) {
            return Ok(());
        }

        // poll bounds the wait so Fixed note-offs still fall due on time
        keys.clear();
        if let Err(error) = source.reads(poll, &mut keys) {
            input.read_failed(io_kind(&error));
            return Err(error);
        }
        for &(got, read) in &keys {
            let help = Msg::HelpRows {
                rows: hits.help_rows.load(Ordering::Relaxed) as usize,
                lines: hits.help_lines.load(Ordering::Relaxed) as usize,
            };
            let ui = &input.model().ui;
            if help
                != (Msg::HelpRows {
                    rows: ui.help.rows,
                    lines: ui.help.lines,
                })
            {
                // the view drew it, so only the view can say
                let _ = input.update(help);
            }
            let msg = match got {
                Read::Key(key) => match stroke(key) {
                    Some(stroke) => {
                        let rows = hits.menu_rows();
                        if rows != input.model().ui.menu.rows {
                            // the view drew it, so only the view can say
                            let _ = input.update(Msg::MenuRows(rows));
                        }
                        Msg::Key(stroke, read)
                    }
                    None => continue,
                },
                Read::Wheel { lines, column, row } => Msg::Scroll(hits.wheel(column, row), lines),
                Read::Click { column, row } => Msg::Click(hits.target(column, row), read),
            };
            if input.update(msg).is_break() {
                return Ok(());
            }
        }

        if input.update(Msg::Tick).is_break() {
            return Ok(());
        }

        // the view has gone, so there is no one left to play for
        if tx.is_abandoned() {
            return Ok(());
        }
        let glance = input.model().glance();
        // a full ring is offered the same glance again next poll
        if glance != shown && tx.push(glance).is_ok() {
            shown = glance;
            view.unpark();
        }
    }
}

fn io_kind(error: &anyhow::Error) -> std::io::ErrorKind {
    error
        .downcast_ref::<std::io::Error>()
        .map_or(std::io::ErrorKind::Other, std::io::Error::kind)
}

/// What the view draws from that stays put while playing.
struct Still {
    keymap: Keymap,
    freqs: Freqs,
    names: Names,
    /// before the first key
    glance: Glance,
    notice: Option<&'static str>,
    look: Look,
    hits: Hits,
    boxes: Boxes,
    /// what each MIDI input holds, written by the ports' threads
    pressed: std::sync::Arc<crate::input::midi::Pressed>,
    topology: Topology,
    grid: Grid,
    /// monitors and mutes, read each frame
    shown: Shown,
    scene: String,
    /// what the scene menu lists
    scenes: Vec<String>,
    /// the output device's name, which input.audio shares
    device: String,
    /// whether input.audio opened beside the output
    audio_in: bool,
    /// the window each stream event covers
    stream_window: Duration,
}

/// The parts of a session the view reads while the input thread has the
/// rest.
struct Lent<'a> {
    stats: &'a Stats,
    timing: &'a mut Timing,
    faults: &'a mut Faults,
    sources: &'a mut Sources,
    log: &'a mut Log,
    /// `None` when nothing feeds the log pane but the scene
    queue: &'a mut Option<Queue>,
}

/// Redraw every `poll`, and at once when the input thread reports a change,
/// until it stops.
fn drive(
    terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    lent: Lent,
    still: &Still,
    mut rx: rtrb::Consumer<Glance>,
    config: &TuiConfig,
) -> anyhow::Result<()> {
    let Lent {
        stats,
        timing,
        faults,
        sources,
        log,
        queue,
    } = lent;
    let output_rate = sources
        .rate_of(StreamName::OutputAudio.name())
        .unwrap_or(0.0);
    // the clip count the last frame saw, to log only what is new
    let mut clips = 0;
    let rate = (0..sources.len())
        .map(|i| sources.rate(i))
        .fold(0.0, f32::max);
    let history = rate * config.scope_history.as_secs_f32();
    let mut scope = Scope::new(config.scope_cycles);
    // one window for every tap: the scope's trigger, a transform, and the
    // tuner's lowest pitch all fit
    let tuner = super::pitch::window(rate, &taps::detect(config));
    sources.keep(
        (history.ceil() as usize)
            .max(config.spectrum_size)
            .max(tuner),
    );
    let mut taps = taps(&still.topology, config);
    let mut shown = Vec::with_capacity(still.topology.nodes.len());
    let mut muted = Vec::with_capacity(still.topology.nodes.len());
    let mut latest = Latest::new(config.footer_fade, config.footer_flash, config.footer_blink);
    let mut last = Instant::now();
    let mut glance = still.glance;
    let mut boxes = still.boxes.clone();
    let mut scrolled = glance.ui.scroll;
    // each frame's snapshot resets the gauges, so the window's are kept here
    let mut window = crate::audio::Window::new(Instant::now());

    loop {
        let start = Instant::now();
        // one snapshot() per frame gauges reset,
        // so widgets must share one capture
        let snap = stats.snapshot();
        window.saw(&snap);

        let now = Instant::now();
        if window.due(now, still.stream_window) {
            streamed(still, &mut window, now);
        }
        let dt = now - last;
        last = now;
        // saturating, so a counter that somehow went backwards reads clean
        let clipped = snap.clipped.saturating_sub(clips);
        clips = snap.clipped;
        if clipped > 0 {
            crate::audio::events::clipped(config.clip_level, clipped, snap.clipped);
        }

        // spread sorts each window, so it is taken before the draw it
        // would otherwise be counted in
        timing.drain(now);
        // before the log, which shows the warnings it raises
        faults.drain();
        if let Some(queue) = queue.as_mut() {
            log.drain(queue, |event| latest.saw(event, now));
        }
        let counts = queue.as_ref().map_or(Counts::default(), Queue::counts);
        still.shown.read(&mut shown);
        still.shown.read_muted(&mut muted);
        log.show(glance.ui.verbosity);
        scroll_log(log, &scrolled, &glance.ui.scroll);
        scrolled = glance.ui.scroll;
        let latency = stages(&timing.latency, config);
        let fps = timing.latency.view.per_second();

        sources.read();
        scope.tune(glance.sounding.and_then(|note| still.freqs.hz(note)));
        for (tap, &shown) in taps.iter_mut().zip(&shown) {
            let Some(tap) = tap.as_mut().filter(|tap| tap.stream < sources.len()) else {
                continue;
            };
            let rate = sources.rate(tap.stream);
            let window = sources.window(tap.stream);
            let tuning = still.freqs.row(i32::from(still.freqs.root()));
            tap.update(shown, window, rate, &scope, tuning, dt)?;
        }
        boxes.key(
            &still.topology,
            &glance,
            &still.names,
            &still.keymap,
            &still.look,
            config.notes_degrees,
        );
        boxes.press(
            &still.pressed,
            glance.octave.0 - still.keymap.octave,
            &still.names,
            &still.look,
            config.notes_degrees,
        );
        let view = View {
            keymap: &still.keymap,
            glance: &glance,
            snap: &snap,
            rate: output_rate,
            latency: &latency,
            fps,
            requested: match snap.asked_frames {
                0 => timing.requested,
                asked => Some(asked),
            },
            config,
            notice: still.notice,
            log,
            look: &still.look,
            hits: &still.hits,
            topology: &still.topology,
            grid: &still.grid,
            shown: &shown,
            muted: &muted,
            taps: &taps,
            names: &still.names,
            boxes: &boxes,
            message: latest.at(now),
            counts,
            scene: &still.scene,
            scenes: &still.scenes,
        };
        terminal.draw(|frame| draw(frame, &view))?;
        timing.drawn(Instant::now());

        // woken early by a glance, or by the input thread ending
        // poll from the frame's start, not its end, so a frame's own work
        // does not slow the rate below 1000 / poll
        std::thread::park_timeout(config.poll.saturating_sub(start.elapsed()));
        // only the latest copy matters
        while let Ok(next) = rx.pop() {
            glance = next;
        }
        // quit, an interrupt, or an input error, which the caller reports;
        // drained once more for a fault the input thread pushed on its way out
        if rx.is_abandoned() {
            faults.drain();
            streamed(still, &mut window, Instant::now());
            return Ok(());
        }
    }
}

/// Logs each open stream's event for the window ending `now`.
fn streamed(still: &Still, window: &mut crate::audio::Window, now: Instant) {
    let (span, readings) = window.close(now);
    crate::audio::events::stream(&still.device, span, &readings);
    if still.audio_in {
        crate::audio::events::input_stream(&still.device, span, &readings);
    }
}

mod log;

#[cfg(test)]
mod tests;
