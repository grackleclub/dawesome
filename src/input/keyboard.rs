use std::collections::HashMap;
use std::time::Instant;

use crate::graph::{Dir, Monitor};
use crate::spec::{Event, Key, Keymap, Navigate};

/// One key event, translated by the view from whatever its library reports,
/// so this module names no terminal library.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stroke {
    pub(crate) key: Key,
    pub(crate) kind: Kind,
    pub(crate) ctrl: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind {
    Press,
    Release,
    Repeat,
}

impl Stroke {
    /// Whether any of `keys` names this stroke. A plain binding ignores
    /// ctrl, as every binding did before ctrl could be named.
    fn bound(self, keys: &[Key]) -> bool {
        keys.iter().any(|&key| match key {
            Key::Ctrl(ch) => self.ctrl && self.key == Key::Char(ch),
            key => key == self.key,
        })
    }
}

/// Every MIDI pitch, the most notes that can sound at once.
pub(crate) const PITCHES: usize = 128;

/// How a note ends. Only the keyboard needs this: a terminal may not report
/// key release, so in `Fixed` mode the poll loop schedules the note-off
/// itself, after the keymap's `gate`. MIDI has real note-off and never comes
/// through here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gating {
    Held,
    Fixed,
}

pub(crate) const HELD: usize = 16;

/// Held keys and their notes, newest first, copied for the view without
/// allocating.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Held {
    pub(crate) notes: [(char, u8); HELD],
    pub(crate) len: usize,
    /// how many are held, `len` and past it
    pub(crate) total: usize,
}

/// What the session should do about a key the keyboard has seen. Dispatch stays
/// here rather than in the view sniffing key codes, so the keymap remains the
/// one place a binding is decided.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Outcome {
    Continue,
    /// quit after asking
    Ask,
    Quit,
    Help,
    Stop,
}

/// What a key does in `NAVIGATE`, where no key plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Move(Dir),
    Instrument,
    Toggle(Monitor),
    Diagnostics,
    Verbosity,
    Zoom,
    Mute,
    /// a voice plays; the scene title opens its menu
    Select,
    /// `false` for the one before
    Next(bool),
    /// from 1
    Row(usize),
}

/// Every `NAVIGATE` action but the rows, with its keys: the one table
/// that [`Keyboard::navigate`] and help read.
pub(crate) fn bindings(navigate: &Navigate) -> [(Action, &[Key]); 17] {
    [
        (Action::Move(Dir::Left), &navigate.left),
        (Action::Move(Dir::Down), &navigate.down),
        (Action::Move(Dir::Up), &navigate.up),
        (Action::Move(Dir::Right), &navigate.right),
        (Action::Instrument, &navigate.instrument),
        (
            Action::Toggle(Monitor::Oscilloscope),
            &navigate.oscilloscope,
        ),
        (Action::Toggle(Monitor::Spectrum), &navigate.spectrum),
        (Action::Toggle(Monitor::Peak), &navigate.peak),
        (Action::Toggle(Monitor::PeakHistory), &navigate.peak_history),
        (Action::Toggle(Monitor::Tuner), &navigate.tuner),
        (Action::Diagnostics, &navigate.diagnostics),
        (Action::Verbosity, &navigate.verbosity),
        (Action::Zoom, &navigate.zoom),
        (Action::Mute, &navigate.mute),
        (Action::Select, &navigate.select),
        (Action::Next(true), &navigate.next),
        (Action::Next(false), &navigate.previous),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum MenuKey {
    Up,
    Down,
    PageUp,
    PageDown,
    First,
    Last,
    Pick,
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Move {
    PageUp,
    PageDown,
    Top,
    End,
}

pub(crate) struct Keyboard {
    keymap: Keymap,
    gating: Gating,
    octave: i32,
    /// The note each held key started, oldest first. Recomputing it on
    /// release would orphan the note if the octave moved meanwhile.
    held: Vec<(char, u8)>,
    /// the latest note, for the view to report
    sounding: Option<u8>,
    /// when each `Fixed` note ends; one per note, so a chord releases whole
    release_at: HashMap<u8, Instant>,
    /// when each key last arrived as a press, repeats included, so a
    /// `Fixed` key held down stays one note however long the repeats run
    pressed_at: HashMap<char, Instant>,
    /// when `stop` was last pressed, so a second press can be a double tap
    stopped_at: Option<Instant>,
    /// the last press of any key, for `echo`
    last_press: Option<(Key, bool, Instant)>,
    last_key: Option<char>,
}

impl Keyboard {
    /// Sized up front: a map holds at most one entry per note key in the
    /// keymap, or one per pitch up to [`PITCHES`], so playing never grows one.
    pub(crate) fn new(keymap: Keymap, gating: Gating) -> Self {
        let keys = keymap.notes.len();
        Self {
            octave: keymap.octave,
            keymap,
            gating,
            held: Vec::with_capacity(keys),
            sounding: None,
            release_at: HashMap::with_capacity(PITCHES),
            pressed_at: HashMap::with_capacity(keys),
            stopped_at: None,
            last_press: None,
            last_key: None,
        }
    }

    /// The lowest and highest shift the octave keys can reach.
    fn reach(&self) -> (i32, i32) {
        let start = self.keymap.octave;
        (
            start - self.keymap.octave_low,
            start + self.keymap.octave_high,
        )
    }

    /// The current octave shift, and whether it is the one the keyboard
    /// started at.
    pub(crate) fn octave(&self) -> (i32, bool) {
        (self.octave, self.octave == self.keymap.octave)
    }

    pub(crate) fn sounding(&self) -> Option<u8> {
        self.sounding
    }

    pub(crate) fn last_key(&self) -> Option<char> {
        self.last_key
    }

    pub(crate) fn gating(&self) -> Gating {
        self.gating
    }

    pub(crate) fn held(&self) -> Held {
        let mut held = Held {
            total: self.held.len(),
            ..Held::default()
        };
        for (at, &key) in held.notes.iter_mut().zip(self.held.iter().rev()) {
            *at = key;
            held.len += 1;
        }
        held
    }

    /// With the scene menu open, every press is navigation.
    pub(crate) fn menu(&self, stroke: Stroke) -> Option<MenuKey> {
        let keymap = &self.keymap;
        let moves = [
            (&keymap.navigate.up, MenuKey::Up),
            (&keymap.navigate.down, MenuKey::Down),
            (&keymap.page_up, MenuKey::PageUp),
            (&keymap.page_down, MenuKey::PageDown),
        ];
        let presses = [
            (&keymap.navigate.select, MenuKey::Pick),
            (&keymap.stop, MenuKey::Close),
            (&keymap.scroll_top, MenuKey::First),
            (&keymap.scroll_end, MenuKey::Last),
        ];
        let found = |pairs: &[(&Vec<Key>, MenuKey)]| {
            pairs
                .iter()
                .find_map(|&(keys, does)| stroke.bound(keys).then_some(does))
        };
        match stroke.kind {
            Kind::Press => found(&moves).or_else(|| found(&presses)),
            Kind::Repeat => found(&moves),
            Kind::Release => None,
        }
    }

    /// The resolved layout, so a view can show what the bindings are rather
    /// than restate them in prose that drifts.
    pub(crate) fn keymap(&self) -> &Keymap {
        &self.keymap
    }

    /// Dispatch for a press answering the quit prompt: `Quit` for
    /// `quit_now`, otherwise `Continue`, and nothing sounds.
    pub(crate) fn answer(&self, stroke: Stroke) -> Outcome {
        if stroke.bound(&self.keymap.quit_now) {
            return Outcome::Quit;
        }
        Outcome::Continue
    }

    pub(crate) fn help(&self, stroke: Stroke) -> bool {
        stroke.kind == Kind::Press && stroke.bound(&self.keymap.help)
    }

    /// Whether `stroke` asks to quit from help: `q`, or a quit key.
    pub(crate) fn asks(&self, stroke: Stroke) -> bool {
        let q = stroke.key == Key::Char('q') && !stroke.ctrl;
        stroke.kind == Kind::Press && (q || stroke.bound(&self.keymap.quit))
    }

    pub(crate) fn stops(&self, stroke: Stroke) -> bool {
        stroke.kind == Kind::Press && stroke.bound(&self.keymap.stop)
    }

    /// The scroll `stroke` is bound to, if it is a press of one.
    pub(crate) fn scroll(&self, stroke: Stroke) -> Option<Move> {
        if stroke.kind != Kind::Press {
            return None;
        }
        let keymap = &self.keymap;
        [
            (&keymap.page_up, Move::PageUp),
            (&keymap.page_down, Move::PageDown),
            (&keymap.scroll_top, Move::Top),
            (&keymap.scroll_end, Move::End),
        ]
        .into_iter()
        .find_map(|(keys, by)| stroke.bound(keys).then_some(by))
    }

    /// A move also takes a held key's repeats, so holding it keeps moving.
    pub(crate) fn navigate(&self, stroke: Stroke) -> Option<Action> {
        let navigate = &self.keymap.navigate;
        let takes = |action: &Action| match stroke.kind {
            Kind::Press => true,
            Kind::Repeat => matches!(action, Action::Move(_)),
            Kind::Release => false,
        };
        let bound = bindings(navigate)
            .into_iter()
            .find(|(action, keys)| takes(action) && stroke.bound(keys))
            .map(|(action, _)| action);
        let row = || {
            navigate
                .rows
                .iter()
                .position(|&key| key.is_some_and(|key| stroke.bound(&[key])))
                .map(|i| Action::Row(i + 1))
        };
        bound.or_else(|| row().filter(|_| stroke.kind == Kind::Press))
    }

    /// The keys that act in every mode: quit, help and `stop`.
    pub(crate) fn control(&mut self, stroke: Stroke, out: &mut Vec<Event>) -> Option<Outcome> {
        if stroke.kind != Kind::Press {
            return None;
        }
        let keymap = &self.keymap;
        if stroke.bound(&keymap.quit_now) {
            return Some(Outcome::Quit);
        }
        if stroke.bound(&keymap.quit) {
            return Some(Outcome::Ask);
        }
        if stroke.bound(&keymap.help) {
            return Some(Outcome::Help);
        }
        if stroke.bound(&keymap.stop) {
            return Some(self.silence(out));
        }
        None
    }

    /// Ends every note; a double tap also sends all sound off.
    pub(crate) fn silence(&mut self, out: &mut Vec<Event>) -> Outcome {
        self.stop(Instant::now(), out);
        Outcome::Stop
    }

    /// Read `stroke`, appending any note events it causes to `out`.
    /// The caller has already offered `stroke` to `control`, so a control
    /// key in the note grid never sounds.
    pub(crate) fn handle(&mut self, stroke: Stroke, out: &mut Vec<Event>) -> Outcome {
        match stroke.kind {
            Kind::Press => self.press(stroke, out),
            // release only arrives when gating is Held;
            // in Fixed mode, `tick` ends the note
            Kind::Release => {
                if let Key::Char(ch) = stroke.key {
                    self.release(ch, out);
                }
            }
            Kind::Repeat => {}
        }
        Outcome::Continue
    }

    fn press(&mut self, stroke: Stroke, out: &mut Vec<Event>) {
        if stroke.bound(&self.keymap.octave_up) {
            self.octave = (self.octave + 1).min(self.reach().1);
            return;
        }
        if stroke.bound(&self.keymap.octave_down) {
            self.octave = (self.octave - 1).max(self.reach().0);
            return;
        }

        let Key::Char(ch) = stroke.key else {
            return;
        };
        let Some(&base) = self.keymap.notes.get(&ch) else {
            return;
        };
        if self.repeated(ch, Instant::now()) {
            return;
        }
        let Some(note) = shift(base, self.octave) else {
            return;
        };

        self.last_key = Some(ch);
        self.held.retain(|&(key, _)| key != ch);
        self.held.push((ch, note));
        self.sounding = Some(note);
        for &instrument in &self.keymap.instruments {
            out.push(Event::NoteOn {
                instrument,
                note,
                velocity: self.keymap.velocity,
                root: None,
            });
        }

        // a retrigger replaces its pitch's deadline rather than adding one
        if let Gating::Fixed = self.gating {
            self.release_at
                .insert(note, Instant::now() + self.keymap.gate);
        }
    }

    /// Whether a press is OS autorepeat of the key pressed last: only
    /// under `Fixed`, where no release tells a held key from a new press.
    pub(crate) fn echo(&mut self, stroke: Stroke, now: Instant) -> bool {
        if stroke.kind != Kind::Press || self.gating != Gating::Fixed {
            return false;
        }
        let last = self.last_press.replace((stroke.key, stroke.ctrl, now));
        last.is_some_and(|(key, ctrl, at)| {
            (key, ctrl) == (stroke.key, stroke.ctrl) && now - at < self.keymap.autorepeat
        })
    }

    /// Whether a press of `ch` is an autorepeat rather than a new keystroke.
    /// The terminal sends repeats as presses in both modes, so this decides
    /// from what the keyboard already knows.
    fn repeated(&mut self, ch: char, now: Instant) -> bool {
        match self.gating {
            // a key cannot go down twice without a release in between
            Gating::Held => self.held.iter().any(|&(key, _)| key == ch),
            // no release ever arrives, so only timing tells them apart;
            // the keymap's `autorepeat` is how close counts
            Gating::Fixed => self
                .pressed_at
                .insert(ch, now)
                .is_some_and(|last| now - last < self.keymap.autorepeat),
        }
    }

    fn release(&mut self, ch: char, out: &mut Vec<Event>) {
        if let Some(at) = self.held.iter().position(|&(key, _)| key == ch) {
            let (_, note) = self.held.remove(at);
            self.end(note, out);
        }
    }

    /// Call once per poll iteration. Ends every `Fixed` note whose time is up.
    pub(crate) fn tick(&mut self, out: &mut Vec<Event>) {
        let now = Instant::now();
        // found one at a time rather than collected, which would allocate
        while let Some(note) = self
            .release_at
            .iter()
            .find(|&(_, &at)| now >= at)
            .map(|(&note, _)| note)
        {
            self.end(note, out);
        }
    }

    /// Emergency silence, bound to whatever the keymap's `stop` list names.
    /// Releases every voice, not only the latest, so nothing is left held.
    pub(crate) fn panic(&mut self, out: &mut Vec<Event>) {
        self.held.clear();
        self.sounding = None;
        self.release_at.clear();
        self.pressed_at.clear();
        for &instrument in &self.keymap.instruments {
            out.push(Event::AllNotesOff { instrument });
        }
    }

    /// A press of `stop`: All Notes Off at once, and All Sound Off as well
    /// when it is a double tap. The first press never waits to learn
    /// whether a second follows.
    fn stop(&mut self, now: Instant, out: &mut Vec<Event>) {
        self.panic(out);
        if self
            .stopped_at
            .is_some_and(|last| now - last < self.keymap.doubletap)
        {
            for &instrument in &self.keymap.instruments {
                out.push(Event::AllSoundOff { instrument });
            }
        }
        self.stopped_at = Some(now);
    }

    fn end(&mut self, note: u8, out: &mut Vec<Event>) {
        // also reached by tick(), which sees no key release, so this is the
        // only place `held` drains one note at a time
        self.held.retain(|&(_, held)| held != note);
        self.release_at.remove(&note);
        if self.sounding == Some(note) {
            self.sounding = None;
        }
        for &instrument in &self.keymap.instruments {
            out.push(Event::NoteOff { instrument, note });
        }
    }
}

fn shift(note: u8, octave: i32) -> Option<u8> {
    let shifted = note as i32 + octave * 12;
    (0..128).contains(&shifted).then_some(shifted as u8)
}

#[cfg(test)]
mod tests;
