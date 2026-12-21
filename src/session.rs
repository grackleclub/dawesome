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
mod published;
mod source;

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use crate::audio::{self, Fault, Faults, Feed, Origin, Player, Record, Reporter, Stamp, Stats};
use crate::input::audio::Channel;
use crate::input::keyboard::{
    Action, Gating, Keyboard, Kind, MenuKey, Move, Outcome, Stroke, PITCHES,
};
use crate::script;
use crate::spec::{Config, Event, Key, Keymap, Severity, StreamName, TuiConfig};
use crate::tree::{Dir, Grid, Role, Streams, Topology};
use crate::{input, output};

pub(crate) use latency::{Latency, Spread, Window};
pub(crate) use mute::Mutes;
pub(crate) use published::Published;
pub(crate) use source::{Pick, Selection, Sources, Stream};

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
    /// The mouse wheel moved this many lines toward older log events, or
    /// newer when negative. It scrolls the log only while the log has
    /// focus.
    Scroll(i64),
    /// A click on what the view drew there, and when it was read.
    Click(Target, Instant),
    /// A click on the scene box: opens the scene menu, or closes it.
    SceneMenu,
    /// A click on the scene menu's entry for this scene.
    Scene(usize),
}

/// What a click landed on, as the view drew it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// a node of the tree, by its index in `topology`
    Node(usize),
    /// the tree's pane, off every node
    Tree,
    /// the log section of the diagnostics pane
    Log,
}

/// The scene menu: how many scenes it lists, the one playing (`None` for a
/// scene from outside the list), its cursor, and the scene chosen, which
/// ends the session so the next can open.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Menu {
    pub(crate) count: usize,
    pub(crate) current: Option<usize>,
    pub(crate) cursor: usize,
    pub(crate) open: bool,
    pub(crate) chosen: Option<usize>,
}

impl Menu {
    /// Opens on the scene playing, or closes; with no scenes it stays shut.
    fn toggle(&mut self) {
        self.open = !self.open && self.count > 0;
        self.cursor = self.current.unwrap_or(0);
    }

    /// Closes, and ends the session for `index` unless it is playing.
    fn choose(&mut self, index: usize) -> ControlFlow<()> {
        self.open = false;
        if index >= self.count || Some(index) == self.current {
            return ControlFlow::Continue(());
        }
        self.chosen = Some(index);
        ControlFlow::Break(())
    }

    /// What a key does while the menu is open, which takes each one whole,
    /// whether or not the layout binds it here: see [`Keyboard::menu`].
    fn key(&mut self, key: Option<MenuKey>) -> ControlFlow<()> {
        let last = self.count.saturating_sub(1);
        match key {
            Some(MenuKey::Up) => self.cursor = self.cursor.saturating_sub(1),
            Some(MenuKey::Down) => self.cursor = (self.cursor + 1).min(last),
            Some(MenuKey::Pick) => return self.choose(self.cursor),
            Some(MenuKey::Close) => self.open = false,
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

/// A mute that only changed the drawing: the node is now `muted`, or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Unimplemented {
    muted: bool,
}

/// What the keyboard does: in `INSTRUMENT` it plays the focused voice, in
/// `NAVIGATE` it moves focus and toggles monitors and never plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Navigate,
    Instrument,
}

/// Everything a view reads. A view gets only `&Model`, so `update` is the
/// one way it changes.
pub(crate) struct Model {
    pub(crate) keyboard: Keyboard,
    /// The same baked table the player reads, copied for the view.
    pub(crate) freqs: crate::spec::Freqs,
    /// What the view calls each note, as the scene's key spells it.
    pub(crate) names: crate::spec::Names,
    /// Whether the help overlay is up.
    pub(crate) help: bool,
    /// Whether the quit prompt is waiting for y or n.
    pub(crate) asking: bool,
    /// What the scope reads.
    pub(crate) scope: Selection,
    /// Each frame source's channel count, for moving `scope` through them.
    pub(crate) streams: Vec<usize>,
    /// Lines a page key moves the log pane: the rows it shows.
    pub(crate) page: i64,
    pub(crate) scroll: Scroll,
    /// whether the log has focus rather than the tree, which keeps `focus`
    /// to return to
    pub(crate) on_log: bool,
    /// whether the scene title on the main pane's top border has focus,
    /// reached by moving up off the tree's top line; `focus` keeps the node
    /// a move down returns to
    pub(crate) on_scene: bool,
    pub(crate) mode: Mode,
    /// the focused node, by its index in `topology`
    pub(crate) focus: usize,
    /// the monitors each node shows, indexed by `Monitor as usize`
    pub(crate) shown: Vec<[bool; 4]>,
    /// bumped on every change to `shown` or `muted`
    pub(crate) shown_epoch: u32,
    /// `shown` and `muted`, as a view on another thread reads them
    pub(crate) published: Published,
    /// whether the diagnostics pane shows
    pub(crate) diagnostics: bool,
    /// the least severe event the log shows
    pub(crate) verbosity: Severity,
    /// whether the focused node shows in place of the tree
    pub(crate) zoomed: bool,
    /// per node, whether it is muted; only a `Role::mutable` one can be
    pub(crate) muted: Vec<bool>,
    /// `muted`, as the rings and the audio callback read it
    pub(crate) mutes: Mutes,
    pub(crate) topology: Topology,
    pub(crate) grid: Grid,
    /// what the last key could not do, for the footer
    pub(crate) notice: Option<&'static str>,
    pub(crate) menu: Menu,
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
    /// A model in `NAVIGATE` on the first node, showing no monitors, until
    /// `launch`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        keyboard: Keyboard,
        freqs: crate::spec::Freqs,
        names: crate::spec::Names,
        scope: Selection,
        streams: Vec<usize>,
        page: i64,
        topology: Topology,
        mutes: Mutes,
    ) -> Self {
        // the audio input is never mixed in yet
        let silent: Vec<bool> = topology
            .nodes
            .iter()
            .map(|node| node.role == Role::Through)
            .collect();
        let published = Published::new(topology.nodes.len());
        for (node, &on) in silent.iter().enumerate() {
            published.set_muted(node, on);
        }
        Self {
            keyboard,
            freqs,
            names,
            help: false,
            asking: false,
            scope,
            streams,
            page,
            scroll: Scroll::default(),
            on_log: false,
            on_scene: false,
            mode: Mode::Navigate,
            focus: 0,
            shown: vec![[false; 4]; topology.nodes.len()],
            shown_epoch: 0,
            published,
            diagnostics: false,
            verbosity: Severity::Info,
            zoomed: false,
            muted: silent,
            mutes,
            grid: Grid::new(&topology),
            topology,
            notice: None,
            menu: Menu::default(),
        }
    }

    /// Ready a session's new model: launched, its log shown from
    /// `verbosity`, which a switch carries over from the scene before.
    pub(crate) fn start(&mut self, config: &TuiConfig, carried: &Carried) {
        self.launch(config);
        self.verbosity = carried.verbosity;
        self.diagnostics = carried.diagnostics;
        // a node the scene before also had keeps its monitors
        for (node, at) in self.topology.nodes.iter().enumerate() {
            let shown = carried
                .shown
                .iter()
                .find(|(key, _)| *key == NodeKey::of(at))
                .map(|&(_, shown)| shown);
            if let Some(shown) = shown {
                self.shown[node] = shown;
                self.published.set(node, shown);
            }
        }
    }

    /// What the next scene's model starts with, so a switch leaves the log,
    /// its pane, and each node's monitors as the player had them.
    pub(crate) fn carried(&self) -> Carried {
        Carried {
            verbosity: self.verbosity,
            diagnostics: self.diagnostics,
            shown: self
                .topology
                .nodes
                .iter()
                .zip(&self.shown)
                .map(|(node, &shown)| (NodeKey::of(node), shown))
                .collect(),
        }
    }

    /// Set the starting mode, focus, and monitors: playing the keyboard's
    /// first voice if it has one, otherwise in `NAVIGATE` on the node the
    /// scope's starting stream names.
    pub(crate) fn launch(&mut self, config: &TuiConfig) {
        self.on_log = false;
        self.on_scene = false;
        self.zoomed = false;
        self.diagnostics = config.diagnostics_visible;
        let show = &config.monitor_show;
        self.shown = self
            .topology
            .nodes
            .iter()
            // a scene's own `show` first, then the settings' for its kind
            .map(|node| {
                node.show.unwrap_or(match node.role {
                    Role::Instrument(_) => show.voice,
                    Role::Through => show.through,
                    Role::Output => show.out,
                    _ => [false; 4],
                })
            })
            .collect();
        for (node, &shown) in self.shown.iter().enumerate() {
            self.published.set(node, shown);
        }
        if let Some(voice) = self.grid.first_voice_of_keyboard(&self.topology) {
            self.mode = Mode::Instrument;
            self.focus_on(voice);
            return;
        }
        self.mode = Mode::Navigate;
        let find = |role| self.topology.nodes.iter().position(|n| n.role == role);
        let out = find(Role::Output);
        let node = match config.source_stream {
            StreamName::InputAudio => find(Role::Through).or(out),
            StreamName::OutputAudio => out,
        };
        if let Some(node) = node {
            self.focus_on(node);
            let channels = self.streams.get(self.scope.stream).copied();
            self.scope.pick =
                pick(config.source_channel, channels.unwrap_or(0)).unwrap_or(Pick::Mix);
        }
    }

    /// Focus `node`; a tapped node also becomes the scope's stream, at its
    /// mix.
    fn focus_on(&mut self, node: usize) {
        self.on_log = false;
        self.on_scene = false;
        // a move off a zoomed node unzooms it first
        self.zoomed &= node == self.focus;
        self.focus = node;
        if let Some(stream) = self.topology.nodes[node].stream {
            self.scope = Selection {
                stream,
                pick: Pick::Mix,
            };
        }
    }

    /// Focus `node`, leaving `INSTRUMENT` and releasing its notes when it
    /// is another node.
    fn move_to(&mut self, node: Option<usize>, events: &mut Vec<Event>) {
        let Some(node) = node.filter(|&node| node != self.focus) else {
            return;
        };
        self.leave_instrument(events);
        self.focus_on(node);
    }

    /// Leave `INSTRUMENT`, releasing its notes, as any move off the voice
    /// does.
    fn leave_instrument(&mut self, events: &mut Vec<Event>) {
        if self.mode == Mode::Instrument {
            self.mode = Mode::Navigate;
            self.keyboard.panic(events);
        }
    }

    /// Focus the log, when it shows.
    fn focus_log(&mut self, events: &mut Vec<Event>) {
        if self.diagnostics {
            self.leave_instrument(events);
            self.on_log = true;
            self.on_scene = false;
        }
    }

    /// Move focus `dir` through the tree: up off its top line to the scene
    /// title, and down or right off the title back to the node it left.
    fn step(&mut self, dir: Dir, events: &mut Vec<Event>) {
        if self.on_scene {
            self.on_scene = !matches!(dir, Dir::Down | Dir::Right);
            return;
        }
        match self.grid.step(self.focus, dir) {
            None if dir == Dir::Up && self.grid.line(self.focus) == 0 => {
                self.leave_instrument(events);
                self.on_log = false;
                self.on_scene = true;
            }
            next => self.move_to(next, events),
        }
    }

    /// The focused node's next channel when it has another, otherwise the
    /// next tapped node in node order.
    fn tab(&mut self, events: &mut Vec<Event>) {
        let nodes = &self.topology.nodes;
        if nodes[self.focus].stream == Some(self.scope.stream) {
            let next = self.scope.next(&self.streams);
            if next.stream == self.scope.stream && next.pick != Pick::Mix {
                self.scope = next;
                return;
            }
        }
        let count = nodes.len();
        let next = (1..=count)
            .map(|i| (self.focus + i) % count)
            .find(|&i| nodes[i].stream.is_some());
        match next {
            // the only tapped node, past its last channel
            Some(node) if node == self.focus => self.focus_on(node),
            next => self.move_to(next, events),
        }
    }

    /// Focus what a click landed on, as a key moving there would, then
    /// select it as `navigate.select` would.
    fn click(&mut self, target: Target, events: &mut Vec<Event>) {
        match target {
            // focus, then select: a voice plays, as a move there and the
            // select key would have it
            Target::Node(node) if node < self.topology.nodes.len() => {
                self.move_to(Some(node), events);
                // a click on the node the title left acts on that node
                self.on_scene = false;
                self.act(Action::Select, events);
            }
            Target::Node(_) => {}
            Target::Tree => {
                self.on_log = false;
                self.on_scene = false;
            }
            Target::Log => self.focus_log(events),
        }
    }

    /// Play the focused voice from the keyboard, or say why it cannot.
    fn play_focused(&mut self) {
        match self.topology.nodes[self.focus].role {
            role if plays(self.keyboard.keymap(), role) => {
                self.on_log = false;
                self.on_scene = false;
                self.mode = Mode::Instrument;
            }
            Role::Instrument(_) => {
                self.notice = Some("the keyboard is not connected to this instrument");
            }
            _ => self.notice = Some("only an instrument plays from the keyboard"),
        }
    }

    /// Mute or unmute the focused node, when mute acts on it.
    /// A voice is muted before it is silenced, so no note on slips
    /// between the two.
    /// Mute only draws on the audio input, which says so.
    fn mute(&mut self, events: &mut Vec<Event>) -> Option<Unimplemented> {
        let role = self.topology.nodes[self.focus].role;
        if self.on_scene || self.on_log || !role.mutable() {
            return None;
        }
        let muted = !self.muted[self.focus];
        self.muted[self.focus] = muted;
        self.published.set_muted(self.focus, muted);
        self.shown_epoch = self.shown_epoch.wrapping_add(1);
        match role {
            Role::Instrument(instrument) => {
                self.mutes.set_voice(instrument, muted);
                if muted {
                    events.push(Event::AllSoundOff { instrument });
                }
            }
            Role::Output => self.mutes.set_out(muted),
            _ => return Some(Unimplemented { muted }),
        }
        None
    }

    /// A press in `NAVIGATE`, which never plays.
    fn act(&mut self, action: Action, events: &mut Vec<Event>) {
        match action {
            Action::Move(dir) => self.step(dir, events),
            Action::Row(number) => {
                if let Some(node) = self.grid.row_voice(number) {
                    self.focus_on(node);
                }
            }
            // the scene title has no voice to play
            Action::Instrument if self.on_scene => {}
            Action::Instrument => self.play_focused(),
            // the title opens its menu, as a click on it does
            Action::Select if self.on_scene => self.menu.toggle(),
            Action::Select => {
                if matches!(self.topology.nodes[self.focus].role, Role::Instrument(_)) {
                    self.play_focused();
                }
            }
            Action::Toggle(monitor) => {
                if self.topology.nodes[self.focus].stream.is_some() {
                    let shown = &mut self.shown[self.focus][monitor as usize];
                    *shown = !*shown;
                    self.published.set(self.focus, self.shown[self.focus]);
                    self.shown_epoch = self.shown_epoch.wrapping_add(1);
                }
            }
            Action::Diagnostics => {
                self.diagnostics = !self.diagnostics;
                // a hidden log cannot keep focus
                self.on_log &= self.diagnostics;
            }
            Action::Zoom => self.zoomed = true,
            Action::Mute => {
                if let Some(Unimplemented { muted }) = self.mute(events) {
                    events::mute_unimplemented(muted);
                }
            }
            Action::Verbosity => {
                self.verbosity = match self.verbosity {
                    Severity::Error => Severity::Warn,
                    Severity::Warn => Severity::Info,
                    Severity::Info => Severity::Debug,
                    Severity::Debug => Severity::Error,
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
        let (flow, origin) = match msg {
            Msg::Key(stroke, read) if self.asking && stroke.kind == Kind::Press => {
                self.asking = false;
                self.notice = None;
                // the answer is taken whole: a no is never also a note
                let flow = match (stroke.key, self.keyboard.answer(stroke)) {
                    (_, Outcome::Quit) => ControlFlow::Break(()),
                    (Key::Char('y' | 'Y'), _) if !stroke.ctrl => ControlFlow::Break(()),
                    _ => ControlFlow::Continue(()),
                };
                (flow, Origin::Key { read })
            }
            // the menu takes a press, or a held key's repeat, whole, as the
            // prompt does, but quit now still quits; a release still ends
            // its note
            Msg::Key(stroke, _) if self.menu.open && stroke.kind != Kind::Release => {
                if stroke.kind == Kind::Press && self.keyboard.answer(stroke) == Outcome::Quit {
                    return ControlFlow::Break(());
                }
                return self.menu.key(self.keyboard.menu(stroke));
            }
            Msg::Key(stroke, read) => {
                // any press closes the overlay and still does what it does,
                // so no key is lost to it; the help key keeps it up
                if stroke.kind == Kind::Press {
                    self.help = false;
                    self.notice = None;
                }
                let flow = match self.key(stroke, events) {
                    Some(Outcome::Quit) => ControlFlow::Break(()),
                    Some(Outcome::Ask) => {
                        self.asking = true;
                        ControlFlow::Continue(())
                    }
                    Some(Outcome::Help) => {
                        self.help = true;
                        ControlFlow::Continue(())
                    }
                    // a NAVIGATE shortcut: in INSTRUMENT it does nothing
                    Some(Outcome::Scope) if self.mode == Mode::Navigate => {
                        self.tab(events);
                        ControlFlow::Continue(())
                    }
                    Some(Outcome::Stop) => {
                        self.mode = Mode::Navigate;
                        self.zoomed = false;
                        ControlFlow::Continue(())
                    }
                    Some(Outcome::Scope | Outcome::Continue) | None => ControlFlow::Continue(()),
                };
                (flow, Origin::Key { read })
            }
            Msg::Tick => {
                // a no-op when Held
                self.keyboard.tick(events);
                (ControlFlow::Continue(()), Origin::Release)
            }
            // plays nothing, so there is no event to time
            Msg::Scroll(lines) => {
                if self.on_log {
                    self.scroll.lines += lines;
                }
                return ControlFlow::Continue(());
            }
            Msg::Click(target, read) => {
                self.click(target, events);
                (ControlFlow::Continue(()), Origin::Key { read })
            }
            Msg::SceneMenu => {
                self.menu.toggle();
                return ControlFlow::Continue(());
            }
            Msg::Scene(index) => return self.menu.choose(index),
        };
        cmds.extend(events.drain(..).map(|event| Cmd::Play(event, origin)));
        flow
    }

    /// Route `stroke` by mode: the controls of every mode first, then the
    /// log's page keys, then the mode's own keys. `None` once the key is
    /// spent.
    fn key(&mut self, stroke: Stroke, events: &mut Vec<Event>) -> Option<Outcome> {
        if let Some(outcome) = self.keyboard.control(stroke, events) {
            return Some(outcome);
        }
        // zoom unzooms in every mode, over a note on its key
        if self.zoomed && self.keyboard.navigate(stroke) == Some(Action::Zoom) {
            self.zoomed = false;
            return None;
        }
        if let Some(by) = self.keyboard.scroll(stroke).filter(|_| self.diagnostics) {
            self.scroll.by(by, self.page);
            return None;
        }
        let navigate = self.keyboard.navigate(stroke);
        match (self.mode, navigate) {
            // the keys of a move that are not characters, the arrows,
            // move focus even while the characters play
            (Mode::Instrument, Some(Action::Move(dir))) if !matches!(stroke.key, Key::Char(_)) => {
                self.step(dir, events);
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
            sounding: self.keyboard.sounding(),
            last_key: self.keyboard.last_key(),
            octave: self.keyboard.octave(),
            reach: self.keyboard.reach(),
            help: self.help,
            asking: self.asking,
            scope: self.scope,
            scroll: self.scroll,
            mode: self.mode,
            focus: self.focus,
            on_log: self.on_log,
            on_scene: self.on_scene,
            diagnostics: self.diagnostics,
            verbosity: self.verbosity,
            zoomed: self.zoomed,
            notice: self.notice,
            shown_epoch: self.shown_epoch,
            menu: self.menu,
        }
    }
}

/// The part of the model that changes while playing, copied out so a view on
/// another thread can draw it without sharing the keyboard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Glance {
    pub(crate) sounding: Option<u8>,
    pub(crate) last_key: Option<char>,
    /// The current shift, and whether it is the one the keyboard started at.
    pub(crate) octave: (i32, bool),
    /// The lowest and highest shift the octave keys can reach.
    pub(crate) reach: (i32, i32),
    pub(crate) help: bool,
    pub(crate) asking: bool,
    pub(crate) scope: Selection,
    pub(crate) scroll: Scroll,
    pub(crate) mode: Mode,
    pub(crate) focus: usize,
    pub(crate) on_log: bool,
    pub(crate) on_scene: bool,
    pub(crate) diagnostics: bool,
    pub(crate) verbosity: Severity,
    pub(crate) zoomed: bool,
    pub(crate) notice: Option<&'static str>,
    /// `Model::shown_epoch`, so a view copies `shown` only when it changed
    pub(crate) shown_epoch: u32,
    pub(crate) menu: Menu,
}

/// Whether the keyboard plays a node of `role`: an instrument it is
/// connected to, the voice `select` enters `INSTRUMENT` on.
pub(crate) fn plays(keymap: &Keymap, role: Role) -> bool {
    matches!(role, Role::Instrument(i) if keymap.instruments.contains(&i))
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
    /// a muted instrument's note on goes no further
    mutes: Mutes,
}

impl Ring {
    // the queue is bounded; a full queue means the audio thread has
    // stalled, and dropping an event is better than blocking input
    fn play(&mut self, event: Event, origin: Origin) {
        if !self.mutes.passes(&event) {
            return;
        }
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
        let mutes = model.mutes.clone();
        Self::new(
            model,
            Ring {
                tx,
                stamps: stamps.remove(0),
                stats: Arc::new(Stats::default()),
                faults: Faults::new(1).ring(),
                labels: Arc::from([]),
                from: input::Source::Keyboard,
                mutes,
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

/// What one session hands the next across a switch: the log's shown
/// level, whether its pane shows, and the monitors each node shows. The
/// settings decide them only at the TUI's first launch.
#[derive(Clone, Debug, PartialEq)]
pub struct Carried {
    pub(crate) verbosity: Severity,
    pub(crate) diagnostics: bool,
    /// by node, indexed by `Monitor as usize`
    pub(crate) shown: Vec<(NodeKey, [bool; 4])>,
}

impl Carried {
    /// At the TUI's first launch: the log shown from `verbosity` up, its
    /// pane and every node's monitors as the settings say.
    pub fn first(config: &TuiConfig, verbosity: Severity) -> Self {
        Self {
            verbosity,
            diagnostics: config.diagnostics_visible,
            shown: Vec::new(),
        }
    }
}

/// A node as the next scene finds it again: its role, whatever its index,
/// and its label, as `Output` or an instrument named `morph`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NodeKey {
    role: std::mem::Discriminant<Role>,
    label: String,
}

impl NodeKey {
    fn of(node: &crate::tree::Node) -> Self {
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
    /// One per device the scene's MIDI inputs name: open, or why not.
    pub(crate) midi: Vec<input::midi::Status>,
    /// The scene's load diagnostics, in its report's order.
    pub(crate) diagnostics: Vec<(Severity, String)>,
    /// What the scene menu lists, and the scene playing.
    pub(crate) scenes: Scenes,
    /// The rate the scene was baked at, which the next is checked at.
    sample_rate: u32,
    /// Kept only so each port stays open until the session drops.
    _midi: Vec<input::midi::Connection>,
    /// Kept only so the stream plays until the session drops.
    _stream: audio::Running,
}

impl Session {
    /// Open the device, load the scene at `path` (or the default without
    /// one), and start it playing from the keyboard, with what `carried`
    /// brings from the session before.
    pub fn open(
        path: Option<&Path>,
        gating: Gating,
        config: &Config,
        carried: Carried,
    ) -> Result<Self, Error> {
        let output = output::audio::open(config.buffer.size)?;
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

        // the view reads the same baked table the player does, and the
        // player takes this copy, so the scene stays whole for the tree.
        // 128 f32 copied once at startup.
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
        .with_mute(mutes.out());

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
        let channels: Vec<usize> = streams.iter().map(Stream::channels).collect();
        let selection = selection(config, &streams)?;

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
                mutes: mutes.clone(),
            })
            .collect();
        let keys = rings.remove(0);
        let mut connections = Vec::new();
        let mut opened = Vec::new();
        for (port, mut ring) in plan.ports.iter().cloned().zip(rings) {
            let name = port.name.clone();
            let sink = move |event, read| ring.play(event, Origin::Midi { read });
            opened.push(input::midi::open(port, sink).map(|connection| {
                input::events::port_opened(&name);
                connections.push(connection);
            }));
        }
        let midi = plan.statuses(&opened);
        midi.iter().for_each(input::events::status);

        let mut model = Model::new(
            Keyboard::new(scene.keymap, gating),
            scene.freqs,
            scene.names,
            selection,
            channels,
            config.tui.log_rows.into(),
            topology,
            mutes,
        );
        model.start(&config.tui, &carried);

        Ok(Self {
            input: Input::new(model, keys),
            timing: Timing {
                latency: Latency::new(config.tui.latency_window),
                requested: output.requested(),
                records,
            },
            stats,
            faults,
            sources: Sources::new(streams, selection),
            midi,
            diagnostics,
            scenes: Scenes::default(),
            sample_rate: output.sample_rate,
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
        self.input.model.menu = Menu {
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
        self.input.model.menu.chosen
    }

    /// Play the listed scene at `index` instead. It loads first, so a scene
    /// that fails leaves this one playing; then this one stops and the new
    /// one opens the device, with its own tree, monitors and starting
    /// mode. An error only when the device does not reopen.
    pub fn switch(
        mut self,
        index: usize,
        gating: Gating,
        config: &Config,
    ) -> Result<Switched, Error> {
        // kept, it plays on until the player chooses again
        self.input.model.menu.chosen = None;
        let Some((scenes, path)) = self.scenes.at(index) else {
            return Ok(Switched::Kept(self, Error::NoScene { index }));
        };
        if let Err(error) = script::load(&path, self.sample_rate, config.custom.as_deref(), config)
        {
            return Ok(Switched::Kept(self, error.into()));
        }
        // the log stays up across the switch, at the level it was shown at,
        // its pane shown or hidden as it was
        let carried = self.input.model.carried();
        drop(self);
        let session = Self::open(Some(&path), gating, config, carried)?;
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

/// The source `settings.lua` starts the scope on, which must be one of
/// `streams`. Any channel of a stream that did not open reads as its mix,
/// since there are no channels to check it against, and the view says the
/// stream is missing.
/// Writes a device file in `custom` for each device among the port
/// `names` that has none, naming each in the log. A file that cannot be
/// written is a warning: the session plays without it.
fn capture(custom: &Path, names: &[String]) -> Vec<String> {
    match script::devices::capture(custom, &input::midi::devices(names)) {
        Ok(wrote) => {
            for file in &wrote {
                script::home::events::device_written(file);
            }
            wrote
        }
        Err(error) => {
            script::home::events::device_not_written(&format!("{error:#}"));
            Vec::new()
        }
    }
}

/// One mono tee per instrument, named by its label: the producers for the
/// player and the streams a view reads, in instrument order.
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

/// The streams and the scene's tree over them: input at 0, output at 1,
/// then one per instrument. The two are made together so the tree's stream
/// indices cannot drift from the order.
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

fn selection(config: &Config, streams: &[Stream]) -> Result<Selection, Error> {
    let name = config.tui.source_stream.name();
    let stream = streams
        .iter()
        .position(|stream| stream.name == name)
        .ok_or(Error::SourceStream { stream: name })?;
    let channels = streams[stream].channels();
    let channel = config.tui.source_channel;
    let pick = pick(channel, channels).ok_or(Error::SourceChannel {
        stream: name,
        channel,
        channels,
    })?;
    Ok(Selection { stream, pick })
}

/// What `settings.lua`'s source `channel`, from 1, reads of a stream with
/// `channels`; `None` past its last. A stream that did not open has none.
fn pick(channel: usize, channels: usize) -> Option<Pick> {
    match channel {
        0 => Some(Pick::Mix),
        _ if channels == 0 => Some(Pick::Mix),
        n if n <= channels => Some(Pick::Channel(n - 1)),
        _ => None,
    }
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

    #[error("settings.lua tui source: stream {stream:?} is not open")]
    SourceStream { stream: &'static str },

    #[error("settings.lua tui source: channel {channel}, but {stream} has {channels}")]
    SourceChannel {
        stream: &'static str,
        channel: usize,
        channels: usize,
    },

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
