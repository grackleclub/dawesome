//! A live session, in the Elm shape `RULES.md` names: a `Model`, the
//! `Msg`s that change it, and the `Cmd`s they ask for, which the
//! session carries out on the output device and the ring into the audio
//! callback.
//!
//! A view reads the model and sends messages, but never builds a session,
//! so a second view can reuse this wiring unchanged.

mod latency;
mod published;
mod source;

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use crate::audio::{self, Fault, Faults, Feed, Origin, Player, Record, Reporter, Stamp, Stats};
use crate::input::audio::Channel;
use crate::input::keyboard::{
    Action, Gating, Held, Keyboard, Kind, MenuKey, Move, Outcome, Stroke, PITCHES,
};
use crate::script;
use crate::spec::{Config, Event, Key, Keymap, Severity, StreamName, TuiConfig};
use crate::tree::{Dir, Grid, Role, Streams, Topology};
use crate::{input, output};

pub(crate) use latency::{Latency, Spread, Window};
pub(crate) use published::Published;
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
    /// The mouse wheel moved this many lines toward older log events, or
    /// newer when negative. It scrolls the log only while the log has
    /// focus.
    Scroll(i64),
    /// A click on what the view drew there, and when it was read.
    Click(Target, Instant),
}

/// What a click landed on, as the view drew it. `update` decides what it
/// does; a target that names a key does what that key does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// a node of the tree, by its index in `topology`
    Node(usize),
    /// the tree's pane, off every node
    Tree,
    /// the log section of the diagnostics pane
    Log,
    /// the scene box, which opens and shuts the scene menu
    Bar,
    /// the open scene menu's entry for this scene
    Scene(usize),
    /// the open scene menu, off its entries
    Menu,
    /// a word naming a `NAVIGATE` key: a border's `zoom`, the footer's
    /// `diagnostics`, the log's `verbosity`, a zoomed node's monitor title
    Word(Action),
    /// the count of warnings or of errors, or the newest of them
    Count(Severity),
    /// the mode tab, or the word on a voice that enters or leaves
    /// `INSTRUMENT`: what `navigate.instrument` or `stop` does there
    Mode,
    /// the quit prompt's y or n
    Answer(bool),
    /// the main pane's `help`
    Help,
    /// none of the above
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
}

/// What lies over the panes and takes input first: at most one at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Overlay {
    None,
    /// the help overlay
    Help,
    /// the quit prompt, waiting for y or n
    Asking,
    /// the scene menu
    Menu,
}

impl Ui {
    /// Opens the scene menu on the scene playing, or closes it; with no
    /// scenes it stays shut.
    fn toggle_menu(&mut self) {
        self.overlay = match self.overlay {
            Overlay::None if self.menu.count > 0 => Overlay::Menu,
            _ => Overlay::None,
        };
        self.menu.cursor = self.menu.current.unwrap_or(0);
    }

    /// Closes the menu, and ends the session for `index` unless it is
    /// playing.
    fn choose(&mut self, index: usize) -> ControlFlow<()> {
        self.overlay = Overlay::None;
        if index >= self.menu.count || Some(index) == self.menu.current {
            return ControlFlow::Continue(());
        }
        self.menu.chosen = Some(index);
        ControlFlow::Break(())
    }

    /// What a key does while the menu is open, which takes each one whole,
    /// whether or not the layout binds it here: see [`Keyboard::menu`].
    fn menu_key(&mut self, key: Option<MenuKey>) -> ControlFlow<()> {
        let menu = &mut self.menu;
        let last = menu.count.saturating_sub(1);
        match key {
            Some(MenuKey::Up) => menu.cursor = menu.cursor.saturating_sub(1),
            Some(MenuKey::Down) => menu.cursor = (menu.cursor + 1).min(last),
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

/// What the keyboard does: in `INSTRUMENT` it plays the focused voice, in
/// `NAVIGATE` it moves focus and toggles monitors and never plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Navigate,
    Instrument,
}

/// What has focus. The tree's node, `Ui::node`, is kept while the log or
/// the scene title has it, so a move returns there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Focus {
    Node,
    /// the log, while the diagnostics pane shows it
    Log,
    /// the scene title on the main pane's top border, reached by moving up
    /// off the tree's top line
    Scene,
}

/// The state a view draws, copied whole into each [`Glance`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ui {
    pub(crate) overlay: Overlay,
    pub(crate) scroll: Scroll,
    pub(crate) mode: Mode,
    pub(crate) focus: Focus,
    /// the focused node, or the one focus returns to, by its index in
    /// `topology`
    pub(crate) node: usize,
    /// whether the diagnostics pane shows
    pub(crate) diagnostics: bool,
    /// the least severe event the log shows
    pub(crate) verbosity: Severity,
    /// whether the focused node shows in place of the tree
    pub(crate) zoomed: bool,
    /// what the last key could not do, for the footer
    pub(crate) notice: Option<&'static str>,
    pub(crate) menu: Menu,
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
    /// the monitors each node shows, read by a view on another thread
    pub(crate) published: Published,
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
    /// A model in `NAVIGATE` on the first node, showing no monitors, until
    /// `start`.
    pub(crate) fn new(
        keyboard: Keyboard,
        freqs: crate::spec::Freqs,
        names: crate::spec::Names,
        page: i64,
        topology: Topology,
    ) -> Self {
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
                notice: None,
                menu: Menu::default(),
            },
            published: Published::new(topology.nodes.len()),
            grid: Grid::new(&topology),
            topology,
        }
    }

    /// Ready a session's new model: its log and pane as `carried` has
    /// them, each node's monitors as the scene before had them, else as
    /// the scene and then the settings say, and playing the keyboard's
    /// first voice if it has one, otherwise in `NAVIGATE` on the output.
    pub(crate) fn start(&mut self, config: &TuiConfig, carried: &Carried) {
        self.ui.focus = Focus::Node;
        self.ui.zoomed = false;
        self.ui.verbosity = carried.verbosity;
        self.ui.diagnostics = carried.diagnostics;
        let show = &config.monitor_show;
        for (i, node) in self.topology.nodes.iter().enumerate() {
            let kept = carried
                .shown
                .iter()
                .find(|(key, _)| *key == NodeKey::of(node))
                .map(|&(_, shown)| shown);
            // a scene's own `show` first, then the settings' for its kind
            let shown = kept.or(node.show).unwrap_or(match node.role {
                Role::Instrument(_) => show.voice,
                Role::Through => show.through,
                Role::Output => show.out,
                _ => [false; 4],
            });
            self.published.set(i, shown);
        }
        if let Some(voice) = self.grid.first_voice_of_keyboard(&self.topology) {
            self.ui.mode = Mode::Instrument;
            self.focus_on(voice);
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

    /// What the next scene's model starts with, so a switch leaves the log,
    /// its pane, and each node's monitors as the player had them.
    pub(crate) fn carried(&self) -> Carried {
        Carried {
            verbosity: self.ui.verbosity,
            diagnostics: self.ui.diagnostics,
            shown: (self.topology.nodes.iter().enumerate())
                .map(|(i, node)| (NodeKey::of(node), self.published.get(i)))
                .collect(),
        }
    }

    /// Focus `node`.
    fn focus_on(&mut self, node: usize) {
        self.ui.focus = Focus::Node;
        // a move off a zoomed node unzooms it first
        self.ui.zoomed &= node == self.ui.node;
        self.ui.node = node;
    }

    /// Focus `node`, leaving `INSTRUMENT` and releasing its notes when it
    /// is another node.
    fn move_to(&mut self, node: Option<usize>, events: &mut Vec<Event>) {
        let Some(node) = node.filter(|&node| node != self.ui.node) else {
            return;
        };
        self.leave_instrument(events);
        self.focus_on(node);
    }

    /// Leave `INSTRUMENT`, releasing its notes, as any move off the voice
    /// does.
    fn leave_instrument(&mut self, events: &mut Vec<Event>) {
        if self.ui.mode == Mode::Instrument {
            self.ui.mode = Mode::Navigate;
            self.keyboard.panic(events);
        }
    }

    /// Focus the log, when it shows.
    fn focus_log(&mut self, events: &mut Vec<Event>) {
        if self.ui.diagnostics {
            self.leave_instrument(events);
            self.ui.focus = Focus::Log;
        }
    }

    /// Move focus `dir` through the tree: up off its top line to the scene
    /// title, and down or right off the title back to the node it left.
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

    /// Focus the next tapped node in node order, wrapping, or with
    /// `forward` false the one before.
    fn next(&mut self, forward: bool, events: &mut Vec<Event>) {
        let nodes = &self.topology.nodes;
        let count = nodes.len();
        let next = (1..=count)
            .map(|i| match forward {
                true => (self.ui.node + i) % count,
                false => (self.ui.node + count - i) % count,
            })
            .find(|&i| nodes[i].stream.is_some());
        match next {
            // the only tapped node, taking focus back from the log or title
            Some(node) if node == self.ui.node => self.focus_on(node),
            next => self.move_to(next, events),
        }
    }

    /// Focus what a click landed on, as a key moving there would, then
    /// select it as `navigate.select` would.
    fn click(&mut self, target: Target, events: &mut Vec<Event>) -> Option<Outcome> {
        match target {
            // focus, then select: a voice plays, as a move there and the
            // select key would have it
            Target::Node(node) if node < self.topology.nodes.len() => {
                self.move_to(Some(node), events);
                // a click on the node the title left acts on that node
                self.ui.focus = Focus::Node;
                self.act(Action::Select, events);
            }
            Target::Node(_) => {}
            Target::Tree => self.ui.focus = Focus::Node,
            Target::Log => self.focus_log(events),
            Target::Bar => self.ui.toggle_menu(),
            // only there while the menu is open, which takes them first;
            // the answers only while the prompt is up
            Target::Scene(_) | Target::Menu | Target::Answer(_) | Target::Blank => {}
            // the rest name keys: a press of one first clears the notice
            Target::Word(action) => {
                self.ui.notice = None;
                match action {
                    // zoom unzooms in every mode, as its key does
                    Action::Zoom if self.ui.zoomed => self.ui.zoomed = false,
                    action => self.act(action, events),
                }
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
        }
        None
    }

    /// A click on the mode: in `INSTRUMENT` what `stop` does; in
    /// `NAVIGATE`, on a voice the keyboard plays, what
    /// `navigate.instrument` does; anywhere else nothing.
    fn mode_click(&mut self, events: &mut Vec<Event>) -> Option<Outcome> {
        match self.ui.mode {
            Mode::Instrument => Some(self.keyboard.silence(events)),
            Mode::Navigate => {
                let role = self.topology.nodes[self.ui.node].role;
                if self.ui.focus != Focus::Scene && plays(self.keyboard.keymap(), role) {
                    self.act(Action::Instrument, events);
                }
                None
            }
        }
    }

    /// Play the focused voice from the keyboard, or say why it cannot.
    fn play_focused(&mut self) {
        match self.topology.nodes[self.ui.node].role {
            role if plays(self.keyboard.keymap(), role) => {
                self.ui.focus = Focus::Node;
                self.ui.mode = Mode::Instrument;
            }
            Role::Instrument(_) => {
                self.ui.notice = Some("the keyboard is not connected to this instrument");
            }
            _ => self.ui.notice = Some("only an instrument plays from the keyboard"),
        }
    }

    /// A press in `NAVIGATE`, which never plays.
    fn act(&mut self, action: Action, events: &mut Vec<Event>) {
        match action {
            Action::Move(dir) => self.step(dir, events),
            Action::Next(forward) => self.next(forward, events),
            Action::Row(number) => {
                if let Some(node) = self.grid.row_voice(number) {
                    self.focus_on(node);
                }
            }
            // the scene title has no voice to play
            Action::Instrument if self.ui.focus == Focus::Scene => {}
            Action::Instrument => self.play_focused(),
            // the title opens its menu, as a click on it does
            Action::Select if self.ui.focus == Focus::Scene => self.ui.toggle_menu(),
            Action::Select => {
                if matches!(self.topology.nodes[self.ui.node].role, Role::Instrument(_)) {
                    self.play_focused();
                }
            }
            Action::Toggle(monitor) => {
                let node = self.ui.node;
                if self.topology.nodes[node].stream.is_some() {
                    let mut shown = self.published.get(node);
                    shown[monitor as usize] ^= true;
                    self.published.set(node, shown);
                }
            }
            Action::Diagnostics => {
                self.ui.diagnostics = !self.ui.diagnostics;
                // a hidden log cannot keep focus
                if !self.ui.diagnostics && self.ui.focus == Focus::Log {
                    self.ui.focus = Focus::Node;
                }
            }
            Action::Zoom => self.ui.zoomed = zooms(&self.topology.nodes[self.ui.node]),
            Action::Verbosity => {
                self.ui.verbosity = match self.ui.verbosity {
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
            // the menu takes a press, or a held key's repeat, whole, as the
            // prompt does, but quit now still quits; a release still ends
            // its note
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
            // help takes every press and repeat whole: a help key closes it,
            // quit now still quits, and the rest do nothing; a release
            // still ends its note
            (Overlay::Help, Msg::Key(stroke, _)) if stroke.kind != Kind::Release => {
                if stroke.kind == Kind::Press && self.keyboard.answer(stroke) == Outcome::Quit {
                    return ControlFlow::Break(());
                }
                if self.keyboard.help(stroke) {
                    self.ui.overlay = Overlay::None;
                }
                return ControlFlow::Continue(());
            }
            // an entry picks its scene; the menu off its entries keeps it
            // open; anywhere else, the scene box among them, shuts it and
            // reaches nothing under it
            (Overlay::Menu, Msg::Click(Target::Scene(index), _)) => return self.ui.choose(index),
            (Overlay::Menu, Msg::Click(Target::Menu, _)) => return ControlFlow::Continue(()),
            (Overlay::Menu, Msg::Click(..)) => {
                self.ui.toggle_menu();
                return ControlFlow::Continue(());
            }
            // help and the prompt lie over everything, so a click reaches
            // nothing under them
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
            // plays nothing, so there is no event to time
            (_, Msg::Scroll(lines)) => {
                if self.ui.focus == Focus::Log {
                    self.ui.scroll.lines += lines;
                }
                return ControlFlow::Continue(());
            }
            (Overlay::None, Msg::Click(target, read)) => {
                let outcome = self.click(target, events);
                (self.outcome(outcome), Origin::Key { read })
            }
        };
        cmds.extend(events.drain(..).map(|event| Cmd::Play(event, origin)));
        flow
    }

    /// What a key's or a click's `outcome` does beyond the key itself.
    fn outcome(&mut self, outcome: Option<Outcome>) -> ControlFlow<()> {
        match outcome {
            Some(Outcome::Quit) => return ControlFlow::Break(()),
            Some(Outcome::Ask) => self.ui.overlay = Overlay::Asking,
            Some(Outcome::Help) => self.ui.overlay = Overlay::Help,
            Some(Outcome::Stop) => {
                self.ui.mode = Mode::Navigate;
                self.ui.zoomed = false;
            }
            Some(Outcome::Continue) | None => {}
        }
        ControlFlow::Continue(())
    }

    /// Route `stroke` by mode: the controls of every mode first, then the
    /// log's page keys, then the mode's own keys. `None` once the key is
    /// spent.
    fn key(&mut self, stroke: Stroke, events: &mut Vec<Event>) -> Option<Outcome> {
        if let Some(outcome) = self.keyboard.control(stroke, events) {
            return Some(outcome);
        }
        let navigate = self.keyboard.navigate(stroke);
        // zoom unzooms in every mode, over a note on its key
        if self.ui.zoomed && navigate == Some(Action::Zoom) {
            self.ui.zoomed = false;
            return None;
        }
        if let Some(by) = self.keyboard.scroll(stroke).filter(|_| self.ui.diagnostics) {
            self.ui.scroll.by(by, self.page);
            return None;
        }
        match (self.ui.mode, navigate) {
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
    /// The keyboard's held keys, newest first.
    pub(crate) held: Held,
    /// Whether the terminal reports key release.
    pub(crate) gating: Gating,
    /// The current shift, and whether it is the one the keyboard started at.
    pub(crate) octave: (i32, bool),
}

/// Whether `node` zooms: only a node with a monitor tap has anything to
/// enlarge.
pub(crate) fn zooms(node: &crate::tree::Node) -> bool {
    node.stream.is_some()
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
        .with_pool_tees(pool_tees);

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
            config.tui.log_rows.into(),
            topology,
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
            sources: Sources::new(streams),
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
        self.input.model.ui.menu.chosen = None;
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
