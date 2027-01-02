//! A live session, in the Elm shape `RULES.md` names: a `Model`, the
//! `Msg`s that change it, and the `Cmd`s they ask for, which the
//! session carries out on the output device and the ring into the audio
//! callback.
//!
//! A view reads the model and sends messages, but never builds a session,
//! so a second view can reuse this wiring unchanged.

mod events;
mod latency;
mod mute;
mod shown;
mod source;

use crate::graph::Monitor;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use crate::audio::{self, Fault, Faults, Feed, Origin, Player, Record, Reporter, Stamp, Stats};
use crate::graph::{Dir, Grid, Role, Streams, Topology};
use crate::input::audio::Channel;
use crate::input::keyboard::{
    Action, Gating, Held, Keyboard, Kind, MenuKey, Move, Outcome, Stroke, PITCHES,
};
use crate::script;
use crate::spec::{Config, Event, Key, Keymap, Severity, StreamName, TuiConfig};
use crate::{input, output};

pub(crate) use latency::{Latency, Spread, Window};
pub(crate) use mute::{Mutes, OnMuted};
pub(crate) use shown::Shown;
pub(crate) use source::{Sources, Stream};

/// The most events one message makes: a tick can end every pitch at once.
const EVENTS: usize = PITCHES;

/// What a view sends the session. A view reads its own library's input and
/// translates it into one of these, so the session never names that library.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Msg {
    /// A key, and when it was read.
    Key(Stroke, Instant),
    /// Once per poll: ends every `Fixed` note whose time is up.
    Tick,
    /// Wheel lines over what the pointer is on: toward older log events,
    /// or up help; negative the other way.
    Scroll(Target, i64),
    Click(Target, Instant),
    /// how many scenes the open menu shows, for its page keys
    MenuRows(usize),
    /// how many lines the open help box shows, and how many it has
    HelpRows {
        rows: usize,
        lines: usize,
    },
}

/// What a click landed on. `update` decides what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Node(usize),
    /// the graph's pane, off every node
    Graph,
    Log,
    Bar,
    Scene(usize),
    /// the open scene menu, off its entries
    Menu,
    Word(Action),
    /// the count of warnings or errors, or the newest of them
    Count(Severity),
    /// the mode tab, or a voice's word that enters or leaves `INSTRUMENT`
    Mode,
    Answer(bool),
    Help,
    /// help's quit hint, which asks
    Quit,
    /// off an open help box
    Off,
    Blank,
}

/// The scene menu: how many scenes it lists, the one playing (`None` for a
/// scene from outside the list), its cursor, and the scene chosen, which
/// ends the session so the next can open.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Menu {
    pub(crate) count: usize,
    pub(crate) current: Option<usize>,
    pub(crate) cursor: usize,
    pub(crate) chosen: Option<usize>,
    /// how many scenes it shows as last drawn, which a page key moves by
    pub(crate) rows: usize,
}

/// What the help box shows of its body, as last drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct HelpView {
    /// the first line shown
    pub(crate) top: usize,
    /// how many lines it shows
    pub(crate) rows: usize,
    /// how many lines there are
    pub(crate) lines: usize,
}

impl HelpView {
    fn last(&self) -> usize {
        self.lines.saturating_sub(self.rows)
    }

    fn by(&mut self, lines: i64) {
        let top = i64::try_from(self.top)
            .unwrap_or(i64::MAX)
            .saturating_add(lines);
        self.top = usize::try_from(top.max(0)).unwrap_or(0).min(self.last());
    }

    fn key(&mut self, key: MenuKey) {
        let page = i64::try_from(self.rows.max(1)).unwrap_or(1);
        match key {
            MenuKey::Up => self.by(-1),
            MenuKey::Down => self.by(1),
            MenuKey::PageUp => self.by(-page),
            MenuKey::PageDown => self.by(page),
            MenuKey::First => self.top = 0,
            MenuKey::Last => self.top = self.last(),
            MenuKey::Pick | MenuKey::Close => {}
        }
    }
}

/// What lies over the panes and takes input first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Overlay {
    None,
    Help,
    Asking,
    Menu,
}

impl Ui {
    fn toggle_menu(&mut self) {
        self.overlay = match self.overlay {
            Overlay::None if self.menu.count > 0 => Overlay::Menu,
            _ => Overlay::None,
        };
        self.menu.cursor = self.menu.current.unwrap_or(0);
    }

    /// Ends the session for `index` unless it is playing.
    fn choose(&mut self, index: usize) -> ControlFlow<()> {
        self.overlay = Overlay::None;
        if index >= self.menu.count || Some(index) == self.menu.current {
            return ControlFlow::Continue(());
        }
        self.menu.chosen = Some(index);
        ControlFlow::Break(())
    }

    fn menu_key(&mut self, key: Option<MenuKey>) -> ControlFlow<()> {
        let menu = &mut self.menu;
        let last = menu.count.saturating_sub(1);
        match key {
            Some(MenuKey::Up) => menu.cursor = menu.cursor.saturating_sub(1),
            Some(MenuKey::Down) => menu.cursor = (menu.cursor + 1).min(last),
            Some(MenuKey::PageUp) => menu.cursor = menu.cursor.saturating_sub(menu.rows.max(1)),
            Some(MenuKey::PageDown) => menu.cursor = (menu.cursor + menu.rows.max(1)).min(last),
            Some(MenuKey::First) => menu.cursor = 0,
            Some(MenuKey::Last) => menu.cursor = last,
            Some(MenuKey::Pick) => return self.choose(self.menu.cursor),
            Some(MenuKey::Close) => self.overlay = Overlay::None,
            None => {}
        }
        ControlFlow::Continue(())
    }
}

/// What `update` asks the session to carry out, so `update` itself touches
/// no ring or device.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Cmd {
    /// an event, and what caused it, carried to the push so it can be timed
    Play(Event, Origin),
}

/// In `INSTRUMENT` the keyboard, which has focus, plays its voices; in
/// `NAVIGATE` it never plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Navigate,
    Instrument,
}

/// What has focus. `Ui::node` is kept while the log or title has it, so a
/// move returns there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Focus {
    Node,
    Log,
    /// the scene title, reached by moving up off the graph's top line
    Scene,
}

/// The state a view draws, copied whole into each [`Glance`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ui {
    pub(crate) overlay: Overlay,
    pub(crate) scroll: Scroll,
    pub(crate) mode: Mode,
    pub(crate) focus: Focus,
    /// the focused node, or the one focus returns to
    pub(crate) node: usize,
    pub(crate) diagnostics: bool,
    /// the least severe event the log shows
    pub(crate) verbosity: Severity,
    /// showing [`zoomed_on`] alone
    pub(crate) zoomed: bool,
    /// the monitor Tab chose while playing; `None` follows focus
    pub(crate) zoom: Option<usize>,
    /// what the last key could not do, for the footer
    pub(crate) notice: Option<&'static str>,
    pub(crate) menu: Menu,
    pub(crate) help: HelpView,
}

/// Everything a view reads. A view gets only `&Model`, so `update` is the
/// one way it changes.
pub(crate) struct Model {
    pub(crate) keyboard: Keyboard,
    /// The same baked table the player reads, copied for the view.
    pub(crate) freqs: crate::spec::Freqs,
    /// What the view calls each note, as the scene's key spells it.
    pub(crate) names: crate::spec::Names,
    /// Lines a page key moves the log pane: the rows it shows.
    pub(crate) page: i64,
    pub(crate) ui: Ui,
    /// read by a view on another thread
    pub(crate) shown: Shown,
    /// what each node shows before any toggle, so only toggles carry
    unset: Vec<[bool; Monitor::COUNT]>,
    /// for the rings and the audio callback
    pub(crate) mutes: Mutes,
    pub(crate) on_muted: OnMuted,
    pub(crate) topology: Topology,
    pub(crate) grid: Grid,
}

/// How the log pane has been asked to move, so the view, which keeps the
/// log, can tell new requests from a glance it has seen: the latest jump
/// to an end, counted, then lines since it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Scroll {
    pub(crate) jumps: u32,
    pub(crate) jump: Jump,
    /// lines toward older events since `jump`, net
    pub(crate) lines: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Jump {
    Top,
    /// the newest, following
    #[default]
    End,
}

impl Scroll {
    fn by(&mut self, by: Move, page: i64) {
        match by {
            Move::PageUp => self.lines += page,
            Move::PageDown => self.lines -= page,
            Move::Top => self.jump_to(Jump::Top),
            Move::End => self.jump_to(Jump::End),
        }
    }

    fn jump_to(&mut self, jump: Jump) {
        self.jumps = self.jumps.wrapping_add(1);
        self.jump = jump;
        self.lines = 0;
    }
}

impl Model {
    /// In `NAVIGATE` on the first node, showing nothing, until `start`.
    pub(crate) fn new(
        keyboard: Keyboard,
        freqs: crate::spec::Freqs,
        names: crate::spec::Names,
        page: i64,
        topology: Topology,
        mutes: Mutes,
    ) -> Self {
        let shown = Shown::new(topology.nodes.len());
        for (at, node) in topology.nodes.iter().enumerate() {
            // the audio input is not mixed in
            shown.set_muted(at, node.role == Role::AudioIn);
        }
        Self {
            keyboard,
            freqs,
            names,
            page,
            ui: Ui {
                overlay: Overlay::None,
                scroll: Scroll::default(),
                mode: Mode::Navigate,
                focus: Focus::Node,
                node: 0,
                diagnostics: false,
                verbosity: Severity::Info,
                zoomed: false,
                zoom: None,
                notice: None,
                menu: Menu::default(),
                help: HelpView::default(),
            },
            shown,
            unset: vec![[false; Monitor::COUNT]; topology.nodes.len()],
            mutes,
            on_muted: OnMuted::Warn,
            grid: Grid::new(&topology),
            topology,
        }
    }

    /// Takes the log and monitors from `persisted`, then plays from the
    /// keyboard, or navigates on the output when there is none.
    pub(crate) fn start(&mut self, config: &TuiConfig, persisted: &Persisted) {
        self.ui.focus = Focus::Node;
        self.ui.zoomed = false;
        self.on_muted = OnMuted::new(config.unmute_auto, config.unmute_warn);
        self.ui.verbosity = persisted.verbosity;
        self.ui.diagnostics = persisted.diagnostics;
        let show = &config.monitor_show;
        for (i, node) in self.topology.nodes.iter().enumerate() {
            let kept = persisted
                .shown
                .iter()
                .find(|(key, _)| *key == NodeKey::of(node))
                .map(|&(_, shown)| shown);
            // a scene's own `show` beats the settings'
            let unset = node.show.unwrap_or(match node.role {
                Role::Instrument(_) => show.voice,
                Role::AudioIn => show.input,
                Role::Output => show.out,
                _ => [false; Monitor::COUNT],
            });
            self.unset[i] = unset;
            self.shown.set(i, kept.unwrap_or(unset));
        }
        let keymap = self.keyboard.keymap();
        let keyboard = (self.topology.nodes.iter())
            .position(|node| node.role == Role::Keyboard)
            .and_then(|node| keyboard_of(&self.topology, keymap, node));
        if let Some(keyboard) = keyboard {
            self.ui.mode = Mode::Instrument;
            self.focus_on(keyboard);
            return;
        }
        self.ui.mode = Mode::Navigate;
        let out = self
            .topology
            .nodes
            .iter()
            .position(|n| n.role == Role::Output);
        if let Some(out) = out {
            self.focus_on(out);
        }
    }

    /// What the next scene's model starts with.
    pub(crate) fn persisted(&self) -> Persisted {
        Persisted {
            verbosity: self.ui.verbosity,
            diagnostics: self.ui.diagnostics,
            shown: (self.topology.nodes.iter().enumerate())
                .map(|(i, node)| (NodeKey::of(node), self.shown.get(i), self.unset[i]))
                .filter(|&(_, shown, unset)| shown != unset)
                .map(|(key, shown, _)| (key, shown))
                .collect(),
        }
    }

    fn focus_on(&mut self, node: usize) {
        self.ui.focus = Focus::Node;
        self.ui.zoomed &= node == self.ui.node;
        if node != self.ui.node {
            self.ui.zoom = None;
        }
        self.ui.node = node;
    }

    /// Leaves `INSTRUMENT` when `node` is another node.
    fn move_to(&mut self, node: Option<usize>, events: &mut Vec<Event>) {
        let Some(node) = node.filter(|&node| node != self.ui.node) else {
            return;
        };
        self.leave_instrument(events);
        self.focus_on(node);
    }

    fn leave_instrument(&mut self, events: &mut Vec<Event>) {
        if self.ui.mode == Mode::Instrument {
            self.ui.mode = Mode::Navigate;
            self.keyboard.panic(events);
        }
    }

    fn focus_log(&mut self, events: &mut Vec<Event>) {
        if self.ui.diagnostics {
            self.leave_instrument(events);
            self.ui.focus = Focus::Log;
        }
    }

    /// Up off the graph's top line reaches the scene title; down or right
    /// off it returns to the node it left.
    fn step(&mut self, dir: Dir, events: &mut Vec<Event>) {
        if self.ui.focus == Focus::Scene {
            if matches!(dir, Dir::Down | Dir::Right) {
                self.ui.focus = Focus::Node;
            }
            return;
        }
        match self.grid.step(self.ui.node, dir) {
            None if dir == Dir::Up && self.grid.line(self.ui.node) == 0 => {
                self.leave_instrument(events);
                self.ui.focus = Focus::Scene;
            }
            next => self.move_to(next, events),
        }
    }

    /// Focus the next tapped node, wrapping, or the one before. A zoom
    /// stays, on the node focused.
    fn next(&mut self, forward: bool, events: &mut Vec<Event>) {
        let zoomed = self.ui.zoomed;
        match self.tapped_after(self.ui.node, forward) {
            // takes focus back from the log or title
            Some(node) if node == self.ui.node => self.focus_on(node),
            next => self.move_to(next, events),
        }
        self.ui.zoomed = zoomed;
    }

    /// While playing zoomed, show the next tapped node, wrapping, or the
    /// one before; the keyboard keeps focus.
    fn next_zoom(&mut self, forward: bool) {
        let Some(shown) = zoomed_on(&self.topology, &self.ui) else {
            return;
        };
        self.ui.zoom = self.tapped_after(shown, forward).or(self.ui.zoom);
    }

    /// The next node after `from` with a monitor tap, wrapping, or the one
    /// before; `from` itself when it is the only one.
    fn tapped_after(&self, from: usize, forward: bool) -> Option<usize> {
        let nodes = &self.topology.nodes;
        let count = nodes.len();
        (1..=count)
            .map(|i| match forward {
                true => (from + i) % count,
                false => (from + count - i) % count,
            })
            .find(|&i| nodes[i].stream.is_some())
    }

    /// A click focuses as a move there would, then acts as `select`.
    fn click(&mut self, target: Target, events: &mut Vec<Event>) -> Option<Outcome> {
        match target {
            // as `select` on the keyboard; any other node only takes focus
            Target::Node(node) if node < self.topology.nodes.len() => {
                self.move_to(Some(node), events);
                self.ui.focus = Focus::Node;
                if self.topology.nodes[node].role == Role::Keyboard {
                    self.play_focused();
                }
            }
            Target::Node(_) => {}
            Target::Graph => self.ui.focus = Focus::Node,
            Target::Log => self.focus_log(events),
            Target::Bar => self.ui.toggle_menu(),
            // only there while the menu or prompt takes them first
            Target::Scene(_) | Target::Menu | Target::Answer(_) | Target::Off | Target::Blank => {}
            // a press of a key clears the notice, so a click does too
            Target::Word(action) => {
                self.ui.notice = None;
                self.act(action, events);
            }
            Target::Count(severity) => {
                self.ui.notice = None;
                self.ui.diagnostics = true;
                self.ui.verbosity = severity;
                self.focus_log(events);
            }
            Target::Mode => {
                self.ui.notice = None;
                return self.mode_click(events);
            }
            Target::Help => {
                self.ui.notice = None;
                return Some(Outcome::Help);
            }
            Target::Quit => return Some(Outcome::Ask),
        }
        None
    }

    /// In `INSTRUMENT` what `stop` does; in `NAVIGATE` on the keyboard or
    /// what it plays, what `navigate.instrument` does; elsewhere nothing.
    fn mode_click(&mut self, events: &mut Vec<Event>) -> Option<Outcome> {
        match self.ui.mode {
            Mode::Instrument => Some(self.keyboard.silence(events)),
            Mode::Navigate => {
                let keyboard = keyboard_of(&self.topology, self.keyboard.keymap(), self.ui.node);
                if self.ui.focus != Focus::Scene && keyboard.is_some() {
                    self.act(Action::Instrument, events);
                }
                None
            }
        }
    }

    /// Plays from the keyboard, which takes focus, when the focused node
    /// is the keyboard or what it plays.
    fn play_focused(&mut self) {
        let keymap = self.keyboard.keymap();
        if let Some(keyboard) = keyboard_of(&self.topology, keymap, self.ui.node) {
            // a zoom stays: it shows what the keyboard plays
            let zoomed = self.ui.zoomed;
            self.focus_on(keyboard);
            self.ui.zoomed = zoomed;
            if self.ui.mode != Mode::Instrument {
                self.ui.mode = Mode::Instrument;
                self.entered_muted();
            }
            return;
        }
        let voice = instrument_of(&self.topology, self.ui.node).unwrap_or(self.ui.node);
        self.ui.notice = Some(match self.topology.nodes[voice].role {
            Role::Instrument(_) => "the keyboard is not connected to this instrument",
            _ => "only an instrument plays from the keyboard",
        });
    }

    /// Once per entry into `INSTRUMENT`, never per note, for each voice
    /// the keyboard plays.
    fn entered_muted(&mut self) {
        let keymap = self.keyboard.keymap();
        let muted: Vec<usize> = (0..self.topology.nodes.len())
            .filter(|&node| plays(keymap, self.topology.nodes[node].role))
            .filter(|&node| self.shown.muted(node))
            .collect();
        for node in muted {
            let voice = &self.topology.nodes[node].label;
            match self.on_muted {
                OnMuted::Unmute => {
                    events::unmuted(voice);
                    self.mute(node);
                }
                OnMuted::Warn => events::playing_muted(voice),
                OnMuted::Nothing => {}
            }
        }
    }

    fn mute(&mut self, node: usize) {
        let toggled = || {
            let muted = !self.shown.muted(node);
            self.shown.set_muted(node, muted);
            muted
        };
        match self.topology.nodes[node].role {
            Role::Instrument(instrument) => self.mutes.set_voice(instrument, toggled()),
            Role::Output => self.mutes.set_out(toggled()),
            // nothing routes it into the mix, so it stays muted
            Role::AudioIn => events::input_audio_stays_muted(),
            _ => {}
        }
    }

    /// A press in `NAVIGATE`, which never plays.
    fn act(&mut self, action: Action, events: &mut Vec<Event>) {
        match action {
            Action::Move(dir) => self.step(dir, events),
            Action::Next(forward) => self.next(forward, events),
            Action::Row(number) => {
                if let Some(node) = self.grid.row(number) {
                    self.focus_on(node);
                }
            }
            Action::Instrument if self.ui.focus == Focus::Scene => {}
            Action::Instrument => self.play_focused(),
            Action::Select if self.ui.focus == Focus::Scene => self.ui.toggle_menu(),
            Action::Select => self.play_focused(),
            // off the graph no node shows focus, so none is acted on
            Action::Toggle(_) | Action::Mute if self.ui.focus != Focus::Node => {}
            Action::Zoom if self.ui.focus != Focus::Node => self.ui.zoomed = false,
            Action::Toggle(monitor) => {
                let node = self.ui.node;
                if self.topology.nodes[node].stream.is_some() {
                    let mut shown = self.shown.get(node);
                    shown[monitor as usize] ^= true;
                    self.shown.set(node, shown);
                }
            }
            Action::Diagnostics => {
                self.ui.diagnostics = !self.ui.diagnostics;
                // a hidden log cannot keep focus
                if !self.ui.diagnostics && self.ui.focus == Focus::Log {
                    self.ui.focus = Focus::Node;
                }
            }
            // the nearest monitor downstream; in `NAVIGATE` it takes focus,
            // in `INSTRUMENT` the keyboard keeps it
            Action::Zoom => match monitor_of(&self.topology, self.ui.node) {
                Some(monitor) if !self.ui.zoomed => {
                    if self.ui.mode == Mode::Navigate {
                        self.focus_on(monitor);
                    }
                    self.ui.zoom = None;
                    self.ui.zoomed = true;
                }
                _ => self.ui.zoomed = false,
            },
            Action::Mute => self.mute(self.ui.node),
            Action::Verbosity => {
                self.ui.verbosity = match self.ui.verbosity {
                    // in the order the divider lists the counts
                    Severity::Debug => Severity::Info,
                    Severity::Info => Severity::Warn,
                    Severity::Warn => Severity::Error,
                    Severity::Error => Severity::Debug,
                };
            }
        }
    }

    /// Apply `msg`, appending what it asks for to `cmds`. `events` is
    /// scratch, empty on entry and on return.
    fn update(
        &mut self,
        msg: Msg,
        events: &mut Vec<Event>,
        cmds: &mut Vec<Cmd>,
    ) -> ControlFlow<()> {
        let msg = match msg {
            Msg::Key(mut stroke, read) if self.keyboard.echo(stroke, Instant::now()) => {
                stroke.kind = Kind::Repeat;
                Msg::Key(stroke, read)
            }
            msg => msg,
        };
        let (flow, origin) = match (self.ui.overlay, msg) {
            (Overlay::Asking, Msg::Key(stroke, read)) if stroke.kind == Kind::Press => {
                self.ui.overlay = Overlay::None;
                self.ui.notice = None;
                // the answer is taken whole: a no is never also a note
                let flow = match (stroke.key, self.keyboard.answer(stroke)) {
                    (_, Outcome::Quit) => ControlFlow::Break(()),
                    (Key::Char('y' | 'Y'), _) if !stroke.ctrl => ControlFlow::Break(()),
                    _ => ControlFlow::Continue(()),
                };
                (flow, Origin::Key { read })
            }
            (Overlay::Asking, Msg::Key(stroke, _)) if stroke.kind == Kind::Repeat => {
                return ControlFlow::Continue(());
            }
            // quit now still quits; a release still ends its note
            (Overlay::Menu, Msg::Key(stroke, _)) if stroke.kind != Kind::Release => {
                if stroke.kind == Kind::Press && self.keyboard.answer(stroke) == Outcome::Quit {
                    return ControlFlow::Break(());
                }
                return self.ui.menu_key(self.keyboard.menu(stroke));
            }
            (Overlay::Asking, Msg::Click(Target::Answer(yes), read)) => {
                self.ui.overlay = Overlay::None;
                self.ui.notice = None;
                let flow = match yes {
                    true => ControlFlow::Break(()),
                    false => ControlFlow::Continue(()),
                };
                (flow, Origin::Key { read })
            }
            // only a help key or stop closes; quit now still quits; q or quit
            // asks; a release still ends its note
            (Overlay::Help, Msg::Key(stroke, _)) if stroke.kind != Kind::Release => {
                if stroke.kind == Kind::Press && self.keyboard.answer(stroke) == Outcome::Quit {
                    return ControlFlow::Break(());
                }
                if self.keyboard.asks(stroke) {
                    self.ui.overlay = Overlay::Asking;
                } else if self.keyboard.help(stroke) || self.keyboard.stops(stroke) {
                    self.ui.overlay = Overlay::None;
                } else if let Some(key) = self.keyboard.menu(stroke) {
                    self.ui.help.key(key);
                }
                return ControlFlow::Continue(());
            }
            // the wheel scrolls toward older log lines, which are above
            (Overlay::Help, Msg::Scroll(Target::Help, lines)) => {
                self.ui.help.by(-lines);
                return ControlFlow::Continue(());
            }
            // a click off the menu shuts it and reaches nothing under it
            (Overlay::Menu, Msg::Click(Target::Scene(index), _)) => return self.ui.choose(index),
            (Overlay::Menu, Msg::Click(Target::Menu, _)) => return ControlFlow::Continue(()),
            (Overlay::Menu, Msg::Click(..)) => {
                self.ui.toggle_menu();
                return ControlFlow::Continue(());
            }
            (Overlay::Help, Msg::Click(Target::Help | Target::Off, _)) => {
                self.ui.overlay = Overlay::None;
                return ControlFlow::Continue(());
            }
            (Overlay::Help, Msg::Click(Target::Quit, _)) => {
                self.ui.overlay = Overlay::Asking;
                return ControlFlow::Continue(());
            }
            (Overlay::Help | Overlay::Asking, Msg::Click(..)) => return ControlFlow::Continue(()),
            (_, Msg::Key(stroke, read)) => {
                if stroke.kind == Kind::Press {
                    self.ui.notice = None;
                }
                let outcome = self.key(stroke, events);
                (self.outcome(outcome), Origin::Key { read })
            }
            (_, Msg::Tick) => {
                // a no-op when Held
                self.keyboard.tick(events);
                (ControlFlow::Continue(()), Origin::Release)
            }
            (_, Msg::MenuRows(rows)) => {
                self.ui.menu.rows = rows;
                return ControlFlow::Continue(());
            }
            (_, Msg::HelpRows { rows, lines }) => {
                let help = &mut self.ui.help;
                (help.rows, help.lines) = (rows, lines);
                help.top = help.top.min(help.last());
                return ControlFlow::Continue(());
            }
            // plays nothing, so there is no event to time
            (_, Msg::Scroll(Target::Log, lines)) => {
                self.ui.scroll.lines += lines;
                return ControlFlow::Continue(());
            }
            (_, Msg::Scroll(..)) => return ControlFlow::Continue(()),
            (Overlay::None, Msg::Click(target, read)) => {
                let outcome = self.click(target, events);
                (self.outcome(outcome), Origin::Key { read })
            }
        };
        cmds.extend(events.drain(..).map(|event| Cmd::Play(event, origin)));
        flow
    }

    fn outcome(&mut self, outcome: Option<Outcome>) -> ControlFlow<()> {
        match outcome {
            Some(Outcome::Quit) => return ControlFlow::Break(()),
            Some(Outcome::Ask) => self.ui.overlay = Overlay::Asking,
            Some(Outcome::Help) => {
                self.ui.overlay = Overlay::Help;
                self.ui.help.top = 0;
            }
            Some(Outcome::Stop) => {
                self.ui.mode = Mode::Navigate;
                self.ui.zoomed = false;
            }
            Some(Outcome::Continue) | None => {}
        }
        ControlFlow::Continue(())
    }

    /// Controls of every mode first, then the page keys, then the mode's
    /// own. `None` once the key is spent.
    fn key(&mut self, stroke: Stroke, events: &mut Vec<Event>) -> Option<Outcome> {
        if let Some(outcome) = self.keyboard.control(stroke, events) {
            return Some(outcome);
        }
        let navigate = self.keyboard.navigate(stroke);
        match self.keyboard.scroll(stroke) {
            // off the log, the ends of the graph
            Some(by @ (Move::Top | Move::End)) if self.ui.focus != Focus::Log => {
                let node = match by {
                    Move::Top => 0,
                    _ => self.topology.nodes.len().saturating_sub(1),
                };
                self.leave_instrument(events);
                self.focus_on(node);
                return None;
            }
            Some(by) if self.ui.diagnostics => {
                self.ui.scroll.by(by, self.page);
                return None;
            }
            _ => {}
        }
        match (self.ui.mode, navigate) {
            // arrows move even while the characters play
            (Mode::Instrument, Some(Action::Move(dir))) if !matches!(stroke.key, Key::Char(_)) => {
                self.step(dir, events);
                None
            }
            // and zoomed, tabs turn through the monitors
            (Mode::Instrument, Some(Action::Next(forward)))
                if self.ui.zoomed && !matches!(stroke.key, Key::Char(_)) =>
            {
                self.next_zoom(forward);
                None
            }
            (Mode::Instrument, _) => Some(self.keyboard.handle(stroke, events)),
            (Mode::Navigate, Some(action)) => {
                self.act(action, events);
                None
            }
            (Mode::Navigate, None) => None,
        }
    }

    pub(crate) fn glance(&self) -> Glance {
        Glance {
            ui: self.ui,
            sounding: self.keyboard.sounding(),
            last_key: self.keyboard.last_key(),
            held: self.keyboard.held(),
            gating: self.keyboard.gating(),
            octave: self.keyboard.octave(),
        }
    }
}

/// The part of the model that changes while playing, copied out so a view on
/// another thread can draw it without sharing the keyboard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Glance {
    pub(crate) ui: Ui,
    pub(crate) sounding: Option<u8>,
    pub(crate) last_key: Option<char>,
    /// newest first
    pub(crate) held: Held,
    pub(crate) gating: Gating,
    /// The current shift, and whether it is the one the keyboard started at.
    pub(crate) octave: (i32, bool),
}

/// What a zoom on `node` enlarges: `node` when it has a monitor tap, else
/// the nearest one downstream.
pub(crate) fn monitor_of(topology: &Topology, node: usize) -> Option<usize> {
    let mut seen = vec![false; topology.nodes.len()];
    let mut queue = std::collections::VecDeque::from([node]);
    while let Some(at) = queue.pop_front() {
        if std::mem::replace(seen.get_mut(at)?, true) {
            continue;
        }
        if topology.nodes[at].stream.is_some() {
            return Some(at);
        }
        let next = topology.edges.iter().filter(|edge| edge.from == at);
        queue.extend(next.map(|edge| edge.to));
    }
    None
}

/// What a zoom shows: the monitor Tab chose while playing, else the one
/// [`monitor_of`] the focused node.
pub(crate) fn zoomed_on(topology: &Topology, ui: &Ui) -> Option<usize> {
    ui.zoom.or_else(|| monitor_of(topology, ui.node))
}

/// The keyboard, when `node` is it, an instrument it plays, or an input
/// connected first to one.
pub(crate) fn keyboard_of(topology: &Topology, keymap: &Keymap, node: usize) -> Option<usize> {
    let keyboard = (topology.nodes.iter()).position(|node| node.role == Role::Keyboard)?;
    let voice = instrument_of(topology, node).unwrap_or(node);
    plays(keymap, topology.nodes.get(voice)?.role).then_some(keyboard)
}

/// Whether the keyboard plays a node of `role`.
pub(crate) fn plays(keymap: &Keymap, role: Role) -> bool {
    matches!(role, Role::Instrument(i) if keymap.instruments.contains(&i))
}

/// The first instrument the input at `node` is connected to.
pub(crate) fn instrument_of(topology: &Topology, node: usize) -> Option<usize> {
    let input = matches!(topology.nodes.get(node)?.role, Role::Keyboard | Role::Midi);
    topology
        .edges
        .iter()
        .filter(|edge| input && edge.from == node)
        .map(|edge| edge.to)
        .find(|&to| matches!(topology.nodes[to].role, Role::Instrument(_)))
}

/// One input's end of the rings into the audio callback, owned by the
/// thread that reads that input.
pub(crate) struct Ring {
    /// The ring's producer; the consumer lives in the audio callback.
    tx: rtrb::Producer<Event>,
    /// One stamp per event in `tx`, pushed just before it.
    stamps: rtrb::Producer<Stamp>,
    stats: Arc<Stats>,
    faults: Reporter,
    /// each instrument's label, by index
    labels: Arc<[String]>,
    /// the input whose events these are
    from: input::Source,
}

impl Ring {
    // the queue is bounded; a full queue means the audio thread has
    // stalled, and dropping an event is better than blocking input
    fn play(&mut self, event: Event, origin: Origin) {
        // checked together, so a stamp is never left without its event;
        // nothing else pushes, so room cannot shrink after
        if self.stamps.slots() == 0 || self.tx.slots() == 0 {
            self.dropped();
            return;
        }
        let pushed = Instant::now();
        // the stamp goes first, so the callback never pops an event whose
        // stamp is not there yet
        if self.stamps.push(Stamp { pushed, origin }).is_err() || self.tx.push(event).is_err() {
            self.dropped();
            return;
        }
        input::note(&event, &self.labels, &self.from);
    }

    fn dropped(&mut self) {
        self.stats.record_dropped();
        self.faults.push(Fault::Dropped);
    }
}

/// The model and the keyboard's ring: everything a message touches.
///
/// `Send` and apart from the stream, so whichever thread reads input owns it
/// and pushes each event the moment it is read. Its scratch is allocated
/// here, so that thread never allocates.
pub(crate) struct Input {
    model: Model,
    ring: Ring,
    events: Vec<Event>,
    cmds: Vec<Cmd>,
}

impl Input {
    fn new(model: Model, ring: Ring) -> Self {
        Self {
            model,
            ring,
            events: Vec::with_capacity(EVENTS),
            cmds: Vec::with_capacity(EVENTS),
        }
    }

    pub(crate) fn model(&self) -> &Model {
        &self.model
    }

    /// Apply `msg`, then carry out what it asked for; `Break` once the
    /// player has quit.
    pub(crate) fn update(&mut self, msg: Msg) -> ControlFlow<()> {
        let mut cmds = std::mem::take(&mut self.cmds);
        let flow = self.model.update(msg, &mut self.events, &mut cmds);
        for cmd in cmds.drain(..) {
            self.run(cmd);
        }
        self.cmds = cmds;
        flow
    }

    /// Count a failed read of input, which ends the session, and report
    /// its kind to the view.
    pub(crate) fn read_failed(&mut self, kind: std::io::ErrorKind) {
        self.ring.stats.record_input_error();
        self.ring.faults.push(Fault::InputKeyboard(kind));
    }

    fn run(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Play(event, origin) => self.ring.play(event, origin),
        }
    }
}

#[cfg(test)]
impl Input {
    /// An input over `model` whose rings nothing reads.
    pub(crate) fn detached(model: Model) -> Self {
        let (tx, _) = rtrb::RingBuffer::new(16);
        let (mut stamps, _, _) = audio::timing(1, 16, 1);
        Self::new(
            model,
            Ring {
                tx,
                stamps: stamps.remove(0),
                stats: Arc::new(Stats::default()),
                faults: Faults::new(1).ring(),
                labels: Arc::from([]),
                from: input::Source::Keyboard,
            },
        )
    }
}

/// The view's side of timing: what the callback records, folded into
/// windows, and the view's own draw rate.
pub(crate) struct Timing {
    pub(crate) latency: Latency,
    /// Frames per callback asked of the device; `None` left it to the
    /// platform.
    pub(crate) requested: Option<u32>,
    records: rtrb::Consumer<Record>,
}

impl Timing {
    /// The view finished drawing a frame at `at`.
    pub(crate) fn drawn(&mut self, at: Instant) {
        self.latency.view.push(at);
    }

    /// Fold in every record the callback has pushed, as of `now`.
    pub(crate) fn drain(&mut self, now: Instant) {
        while let Ok(record) = self.records.pop() {
            self.latency.record(now, record);
        }
        self.latency.prune(now);
    }
}

/// The scenes a session can switch between: those in the home folder's
/// `scene/`, by name, and the one playing.
#[derive(Clone, Debug, Default)]
pub struct Scenes {
    /// the home folder's `scene/`; `None` without a home
    dir: Option<PathBuf>,
    pub(crate) names: Vec<String>,
    /// the playing scene's place in `names`; `None` for a file outside it
    pub(crate) current: Option<usize>,
    /// what the scene bar calls the playing scene
    pub(crate) label: String,
}

impl Scenes {
    /// The scenes in `home`, with `path` playing, or the default without
    /// one.
    pub fn new(home: Option<&Path>, path: Option<&Path>) -> Result<Self, script::Error> {
        let dir = home.map(|home| home.join(script::scenes::DIR));
        let names = match &dir {
            Some(dir) => script::scenes::names(dir)?,
            None => Vec::new(),
        };
        let shown = path.unwrap_or(Path::new(script::scenes::DEFAULT));
        let label = shown.file_stem().map_or_else(
            || shown.display().to_string(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        // a file elsewhere, though it shares a name, is not the listed one
        let listed = match (path, &dir) {
            (None, _) => true,
            (Some(path), Some(dir)) => path.parent() == Some(dir.as_path()),
            (Some(_), None) => false,
        };
        let current = listed
            .then(|| names.iter().position(|name| *name == label))
            .flatten();
        Ok(Self {
            dir,
            names,
            current,
            label,
        })
    }

    /// The listed scene at `index`, playing, and its file.
    fn at(&self, index: usize) -> Option<(Self, PathBuf)> {
        let path = self
            .dir
            .as_ref()?
            .join(format!("{}.lua", self.names.get(index)?));
        let scenes = Self {
            current: Some(index),
            label: self.names[index].clone(),
            ..self.clone()
        };
        Some((scenes, path))
    }
}

/// What one session hands the next across a switch. Settings decide
/// these only at first launch.
#[derive(Clone, Debug, PartialEq)]
pub struct Persisted {
    pub(crate) verbosity: Severity,
    pub(crate) diagnostics: bool,
    /// only the nodes a toggle changed, indexed by `Monitor as usize`
    pub(crate) shown: Vec<(NodeKey, [bool; Monitor::COUNT])>,
}

impl Persisted {
    /// At first launch, as the settings say.
    pub fn first(config: &TuiConfig, verbosity: Severity) -> Self {
        Self {
            verbosity,
            diagnostics: config.diagnostics_visible,
            shown: Vec::new(),
        }
    }
}

/// A node as the next scene finds it: by role and label, not index.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NodeKey {
    role: std::mem::Discriminant<Role>,
    label: String,
}

impl NodeKey {
    fn of(node: &crate::graph::Node) -> Self {
        Self {
            role: std::mem::discriminant(&node.role),
            label: node.label.clone(),
        }
    }
}

/// How [`Session::switch`] went, short of the device failing to reopen.
pub enum Switched {
    /// the new scene is playing
    Now(Session),
    /// the new scene did not load, so the old one plays on
    Kept(Session, Error),
}

/// A scene playing live on the default output device.
pub struct Session {
    input: Input,
    timing: Timing,
    pub(crate) stats: Arc<Stats>,
    faults: Faults,
    /// The frames a view can read, off the audio thread.
    sources: Sources,
    /// Each MIDI input's opened devices, in the scene's order.
    pub(crate) listening: Vec<Vec<String>>,
    /// The notes each MIDI input holds, in the scene's order.
    pub(crate) pressed: Arc<input::midi::Pressed>,
    /// The scene's load diagnostics, in its report's order.
    pub(crate) diagnostics: Vec<(Severity, String)>,
    /// What the scene menu lists, and the scene playing.
    pub(crate) scenes: Scenes,
    /// The rate the scene was baked at, which the next is checked at.
    sample_rate: u32,
    /// Kept only so each port stays open until the session drops.
    _midi: Vec<input::midi::Connection>,
    /// The output device's name, which input.audio shares.
    pub(crate) device: String,
    /// Whether input.audio opened beside the output.
    pub(crate) audio_in: bool,
    /// The window each stream event covers.
    pub(crate) stream_window: std::time::Duration,
    /// Kept only so the stream plays until the session drops.
    _stream: audio::Running,
}

impl Session {
    /// Open the device, load the scene at `path` or the default, and play
    /// it with what `persisted` brings.
    pub fn open(
        path: Option<&Path>,
        gating: Gating,
        config: &Config,
        persisted: Persisted,
    ) -> Result<Self, Error> {
        let output = output::audio::open(config.buffer.size, config.buffer.origin)?;
        let started = std::time::Instant::now();
        let mut scene = match path {
            Some(path) => script::load(path, output.sample_rate, config.custom.as_deref(), config)?,
            None => script::load_default(output.sample_rate, config.custom.as_deref(), config)?,
        };
        let shown = path.map_or(Path::new(script::scenes::DEFAULT), |path| path);
        script::log::loaded(shown, started.elapsed());
        log_scene(&scene);

        let labels: Arc<[String]> = scene
            .reports
            .iter()
            .map(|(label, _)| label.clone())
            .collect();
        let diagnostics = scene
            .every()
            .map(|(about, d)| {
                let text = match about {
                    Some(about) => format!("{about}: {d}"),
                    None => d.to_string(),
                };
                (d.severity(), text)
            })
            .collect();

        // the player takes this copy; 128 f32 copied once at startup
        let freqs = scene.freqs.clone();

        // a scene with no MIDI input never touches the MIDI system
        let names = match scene.midi.is_empty() {
            true => Ok(Vec::new()),
            false => input::midi::names(),
        };
        if let (Ok(names), Some(custom)) = (&names, config.custom.as_deref()) {
            capture(custom, names);
        }
        let plan = input::midi::Plan::new(names, &scene.midi);
        // the keyboard's ring, then one per MIDI port, since a ring takes
        // one producer; the consumers move into the audio callback
        let rings = 1 + plan.ports.len();
        let (txs, rxs): (Vec<_>, Vec<_>) = (0..rings)
            .map(|_| rtrb::RingBuffer::<Event>::new(config.queue))
            .unzip();
        let sample_rate = output.sample_rate as f32;
        let tee_frames =
            |rate: f32| ((rate * config.tui.source_tee.as_secs_f32()).ceil() as usize).max(1);
        let (tee_tx, output_tee) = audio::tee(tee_frames(sample_rate), output.channels);
        let (pool_tees, pool_streams) = pools(&scene, sample_rate, tee_frames(sample_rate));
        let meter = meter_channel(config, output.input.as_ref().map(|c| c.channels))?;
        let mutes = Mutes::new(scene.reports.len());
        let player = Player::new(
            Feed::Live {
                instruments: std::mem::take(&mut scene.timeline.instruments),
                events: rxs,
            },
            freqs,
            sample_rate,
        )
        .with_filter(scene.filter.take())
        .with_output_tee(tee_tx)
        .with_pool_tees(pool_tees)
        .with_mute(mutes.out(), config.mute_fade)
        .with_voice_mutes(mutes.voices(), config.mute_fade);

        let (stamps, recorder, records) =
            audio::timing(rings, config.queue, config.tui.latency_records);
        let stats = Arc::new(Stats::default());
        let mut faults = Faults::new(config.tui.faults);
        // the input's tee is made here, and its stream opened beside the
        // output's, on the output thread
        let mut input_tee = None;
        let input = output.input.as_ref().and_then(|device| {
            let rate = device.sample_rate as f32;
            let (tx, tee) = audio::tee(tee_frames(rate), device.channels);
            input_tee = Some((rate, tee));
            input::audio::prepare(&output, tx, meter, Arc::clone(&stats), &mut faults)
        });
        let stream = output::audio::stream(
            &output,
            player,
            Arc::clone(&stats),
            Some(recorder),
            &mut faults,
            input,
            config.watchdog,
            config.buffer.clone(),
            config.linux.realtime,
        )?;
        let audio_in = input_tee.is_some() && stream.input;
        let heard = match input_tee.filter(|_| stream.input) {
            Some((rate, tee)) => Stream::new(StreamName::InputAudio.name(), rate, tee),
            None => Stream::missing(StreamName::InputAudio.name(), sample_rate),
        };
        let output_stream = Stream::new(StreamName::OutputAudio.name(), sample_rate, output_tee);
        let (streams, topology) = wire(
            &scene,
            audio_in,
            &output.name,
            [heard, output_stream],
            pool_streams,
        );

        let froms = std::iter::once(input::Source::Keyboard)
            .chain(plan.ports.iter().map(input::midi::Port::source));
        let mut rings: Vec<Ring> = txs
            .into_iter()
            .zip(stamps)
            .zip(froms)
            .map(|((tx, stamps), from)| Ring {
                tx,
                stamps,
                stats: Arc::clone(&stats),
                faults: faults.ring(),
                labels: Arc::clone(&labels),
                from,
            })
            .collect();
        let keys = rings.remove(0);
        let pressed = Arc::new(input::midi::Pressed::new(scene.midi.len()));
        let mut connections = Vec::new();
        let mut opened = Vec::new();
        for (port, mut ring) in plan.ports.iter().cloned().zip(rings) {
            let name = port.name.clone();
            let pressed = Arc::clone(&pressed);
            let sink = move |input, event, read| {
                ring.play(event, Origin::Midi { read });
                pressed.note(input, event);
            };
            opened.push(input::midi::open(port, sink).map(|connection| {
                input::events::port_opened(&name);
                connections.push(connection);
            }));
        }
        let midi = plan.statuses(&opened);
        let listening = plan.listening(&scene.midi, &opened);
        midi.iter().for_each(input::events::status);

        let mut model = Model::new(
            Keyboard::new(scene.keymap, gating),
            scene.freqs,
            scene.names,
            config.tui.log_rows.into(),
            topology,
            mutes,
        );
        model.start(&config.tui, &persisted);

        Ok(Self {
            input: Input::new(model, keys),
            timing: Timing {
                latency: Latency::new(config.tui.latency_window),
                requested: output.requested(),
                records,
            },
            stats,
            faults,
            sources: Sources::new(streams),
            listening,
            pressed,
            diagnostics,
            scenes: Scenes::default(),
            sample_rate: output.sample_rate,
            device: output.name.clone(),
            audio_in,
            stream_window: config.log.stream,
            _midi: connections,
            _stream: stream,
        })
    }

    pub(crate) fn model(&self) -> &Model {
        self.input.model()
    }

    /// The scene menu lists `scenes`.
    #[must_use]
    pub fn with_scenes(mut self, scenes: Scenes) -> Self {
        self.input.model.ui.menu = Menu {
            count: scenes.names.len(),
            current: scenes.current,
            ..Menu::default()
        };
        self.scenes = scenes;
        self
    }

    /// The scene the player chose from the menu, if they did rather than
    /// quit.
    pub fn chosen(&self) -> Option<usize> {
        self.input.model.ui.menu.chosen
    }

    /// Play the listed scene at `index` instead. It loads first, so a scene
    /// that fails leaves this one playing. Errors only when the device does
    /// not reopen.
    pub fn switch(
        mut self,
        index: usize,
        gating: Gating,
        config: &Config,
    ) -> Result<Switched, Error> {
        // kept, it plays on until the player chooses again
        self.input.model.ui.menu.chosen = None;
        let Some((scenes, path)) = self.scenes.at(index) else {
            return Ok(Switched::Kept(self, Error::NoScene { index }));
        };
        if let Err(error) = script::load(&path, self.sample_rate, config.custom.as_deref(), config)
        {
            return Ok(Switched::Kept(self, error.into()));
        }
        let persisted = self.input.model.persisted();
        drop(self);
        let session = Self::open(Some(&path), gating, config, persisted)?;
        Ok(Switched::Now(session.with_scenes(scenes)))
    }

    /// The input side, lent to the thread that reads keys, beside the timing,
    /// stats, and faults the view keeps.
    pub(crate) fn split(&mut self) -> Split<'_> {
        Split {
            input: &mut self.input,
            timing: &mut self.timing,
            stats: &self.stats,
            faults: &mut self.faults,
            sources: &mut self.sources,
        }
    }
}

/// A session lent out in parts: the input to the thread that reads keys,
/// the rest to the view.
pub(crate) struct Split<'a> {
    pub(crate) input: &'a mut Input,
    pub(crate) timing: &'a mut Timing,
    pub(crate) stats: &'a Stats,
    pub(crate) faults: &'a mut Faults,
    pub(crate) sources: &'a mut Sources,
}

/// Writes a device file in `custom` for each device among the port
/// `names` that has none, naming each in the log. A file that cannot be
/// written is a warning: the session plays without it.
fn capture(custom: &Path, names: &[String]) {
    match script::devices::capture(custom, &input::midi::devices(names)) {
        Ok(wrote) => wrote
            .iter()
            .for_each(|file| script::home::events::device_written(file)),
        Err(error) => script::home::events::device_not_written(&format!("{error:#}")),
    }
}

/// One mono tee per instrument, in instrument order.
fn pools(
    scene: &crate::spec::Scene,
    rate: f32,
    frames: usize,
) -> (Vec<rtrb::Producer<f32>>, Vec<Stream>) {
    scene
        .reports
        .iter()
        .map(|(label, _)| {
            let (tx, tee) = audio::tee(frames, 1);
            (tx, Stream::new(label.clone(), rate, tee))
        })
        .unzip()
}

/// Input at 0, output at 1, then one per instrument. Made together so the
/// graph's stream indices cannot drift.
fn wire(
    scene: &crate::spec::Scene,
    audio_in: bool,
    out_device: &str,
    devices: [Stream; 2],
    pools: Vec<Stream>,
) -> (Vec<Stream>, Topology) {
    let streams: Vec<Stream> = devices.into_iter().chain(pools).collect();
    let topology = Topology::new(
        scene,
        audio_in,
        out_device,
        &Streams {
            output: 1,
            input: audio_in.then_some(0),
            pools: (2..streams.len()).collect(),
        },
    );
    (streams, topology)
}

/// The channel `settings.lua` gives the input.audio meter, which must be one
/// of its `channels`. With no input.audio there is nothing to check, and
/// the meter says so.
fn meter_channel(config: &Config, channels: Option<usize>) -> Result<Channel, Error> {
    match (config.input.audio.channel, channels) {
        (0, _) | (_, None) => Ok(Channel::All),
        (n, Some(channels)) if n <= channels => Ok(Channel::One(n - 1)),
        (channel, Some(channels)) => Err(Error::MeterChannel { channel, channels }),
    }
}

/// Why a session did not open.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error(transparent)]
    Output(#[from] audio::Error),

    #[error(transparent)]
    Scene(#[from] script::Error),

    #[error("settings.lua input.audio: channel {channel}, but input.audio has {channels}")]
    MeterChannel { channel: usize, channels: usize },

    #[error("no scene {index} to switch to")]
    NoScene { index: usize },
}

/// Logs `scene`'s diagnostics as the sink would; the TUI draws them in its
/// own pane, never on stderr.
fn log_scene(scene: &crate::spec::Scene) {
    crate::diagnostic::log_all(&crate::diagnostic::scene(scene));
}

#[cfg(test)]
pub(crate) mod tests;
