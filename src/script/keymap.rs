use std::collections::HashMap;

use super::{Error, ErrorKind, PathSegment};
use crate::spec::{Diagnostic, DiagnosticKind, Key, Keymap, Navigate};

/// The raw keyboard layout as written in Lua. Field names live here, in
/// the same snake_case the Lua side uses.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyboardConfig {
    layout: Layout,
    // ms, implied rather than spelled in the Lua name
    #[serde(rename = "gate")]
    gate_ms: f64,
    #[serde(rename = "autorepeat_threshold")]
    autorepeat_ms: f64,
    #[serde(rename = "doubletap_threshold")]
    doubletap_ms: f64,
    velocity: u8,
    octave: i32,
    octave_low: i32,
    octave_high: i32,
}

/// Which character plays which note, and every key a layout keeps for
/// control, since a key one layout spends on a note another spends on an
/// octave. A missing control fails the load, as a missing octave key does.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Layout {
    /// Absent when a scene writes its own `notes` without naming them.
    #[serde(default)]
    name: Option<String>,
    /// Character to MIDI note. A float survives here so the range check
    /// below can name it, rather than serde rejecting it unnamed.
    notes: HashMap<String, f64>,
    stop: Vec<String>,
    page_up: Vec<String>,
    page_down: Vec<String>,
    scroll_top: Vec<String>,
    scroll_end: Vec<String>,
    quit: Vec<String>,
    quit_now: Vec<String>,
    octave_up: Vec<String>,
    octave_down: Vec<String>,
    help: Vec<String>,
    navigate: NavigateLayout,
    #[serde(default)]
    note_rows: Vec<String>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct NavigateLayout {
    left: Vec<String>,
    down: Vec<String>,
    up: Vec<String>,
    right: Vec<String>,
    instrument: Vec<String>,
    oscilloscope: Vec<String>,
    spectrum: Vec<String>,
    peak: Vec<String>,
    peak_history: Vec<String>,
    tuner: Vec<String>,
    diagnostics: Vec<String>,
    verbosity: Vec<String>,
    zoom: Vec<String>,
    mute: Vec<String>,
    select: Vec<String>,
    next: Vec<String>,
    previous: Vec<String>,
    rows: Vec<String>,
}

/// The keymap `table` describes. A key bound to two controls stays with
/// one of them, and `warnings` gets which.
pub(super) fn keymap(
    lua: &mlua::Lua,
    table: &mlua::Table,
    warnings: &mut Vec<Diagnostic>,
) -> Result<Keymap, Error> {
    super::schema::KEYBOARD.check(table, None)?;
    let config: KeyboardConfig =
        mlua::LuaSerdeExt::from_value(lua, mlua::Value::Table(table.clone())).map_err(
            |source| ErrorKind::Convert {
                what: "keyboard layout",
                source,
            },
        )?;

    let layout = config.layout;
    let notes = notes(layout.notes)?;

    // a binding is a character or a key name; an unrecognized name is an
    // error rather than a silently dead key
    let bindings = |list: Vec<String>, what: &str| -> Result<Vec<_>, Error> {
        list.into_iter()
            .map(|name| {
                binding(&name).ok_or_else(|| {
                    let error = Error::from(ErrorKind::UnknownKey { key: name });
                    std::iter::once("keyboard")
                        .chain(what.split('.'))
                        .rev()
                        .fold(error, |error, field| {
                            error.within(PathSegment::Field(field.to_string()))
                        })
                })
            })
            .collect()
    };

    let mut controls = [
        ("stop", bindings(layout.stop, "layout.stop")?),
        ("page_up", bindings(layout.page_up, "layout.page_up")?),
        ("page_down", bindings(layout.page_down, "layout.page_down")?),
        (
            "scroll_top",
            bindings(layout.scroll_top, "layout.scroll_top")?,
        ),
        (
            "scroll_end",
            bindings(layout.scroll_end, "layout.scroll_end")?,
        ),
        ("quit", bindings(layout.quit, "layout.quit")?),
        ("quit_now", bindings(layout.quit_now, "layout.quit_now")?),
        ("octave_up", bindings(layout.octave_up, "layout.octave_up")?),
        (
            "octave_down",
            bindings(layout.octave_down, "layout.octave_down")?,
        ),
        ("help", bindings(layout.help, "layout.help")?),
    ];
    let set = super::structure::set(table)?;
    let taken = once_each(&mut controls, |what| set.contains(what))?;
    let [(_, stop), (_, page_up), (_, page_down), (_, scroll_top), (_, scroll_end), (_, quit), (_, quit_now), (_, octave_up), (_, octave_down), (_, help)] =
        controls;

    for warning in taken {
        let mut warning = Diagnostic::new(warning);
        warning.at = super::structure::made_at(table)?;
        warnings.push(warning);
    }

    // NAVIGATE keys act in their own mode, so a note key may be one. They
    // compete only with each other and the every-mode controls; the scene
    // menu uses them too
    let navigate = layout.navigate;
    let numbered = bindings(navigate.rows, "layout.navigate.rows")?;
    let mut group = [
        (
            "navigate.left",
            bindings(navigate.left, "layout.navigate.left")?,
        ),
        (
            "navigate.down",
            bindings(navigate.down, "layout.navigate.down")?,
        ),
        ("navigate.up", bindings(navigate.up, "layout.navigate.up")?),
        (
            "navigate.right",
            bindings(navigate.right, "layout.navigate.right")?,
        ),
        (
            "navigate.instrument",
            bindings(navigate.instrument, "layout.navigate.instrument")?,
        ),
        (
            "navigate.oscilloscope",
            bindings(navigate.oscilloscope, "layout.navigate.oscilloscope")?,
        ),
        (
            "navigate.spectrum",
            bindings(navigate.spectrum, "layout.navigate.spectrum")?,
        ),
        (
            "navigate.peak",
            bindings(navigate.peak, "layout.navigate.peak")?,
        ),
        (
            "navigate.peak_history",
            bindings(navigate.peak_history, "layout.navigate.peak_history")?,
        ),
        (
            "navigate.tuner",
            bindings(navigate.tuner, "layout.navigate.tuner")?,
        ),
        (
            "navigate.diagnostics",
            bindings(navigate.diagnostics, "layout.navigate.diagnostics")?,
        ),
        (
            "navigate.verbosity",
            bindings(navigate.verbosity, "layout.navigate.verbosity")?,
        ),
        (
            "navigate.zoom",
            bindings(navigate.zoom, "layout.navigate.zoom")?,
        ),
        (
            "navigate.mute",
            bindings(navigate.mute, "layout.navigate.mute")?,
        ),
        (
            "navigate.select",
            bindings(navigate.select, "layout.navigate.select")?,
        ),
        (
            "navigate.next",
            bindings(navigate.next, "layout.navigate.next")?,
        ),
        (
            "navigate.previous",
            bindings(navigate.previous, "layout.navigate.previous")?,
        ),
        ("navigate.rows", numbered.clone()),
        ("stop", stop),
        ("page_up", page_up),
        ("page_down", page_down),
        ("scroll_top", scroll_top),
        ("scroll_end", scroll_end),
        ("quit", quit),
        ("quit_now", quit_now),
        ("help", help),
    ];
    for warning in once_each(&mut group, |what| set.contains(what))? {
        let mut warning = Diagnostic::new(warning);
        warning.at = super::structure::made_at(table)?;
        warnings.push(warning);
    }
    let [(_, left), (_, down), (_, up), (_, right), (_, instrument), (_, oscilloscope), (_, spectrum), (_, peak), (_, peak_history), (_, tuner), (_, diagnostics), (_, verbosity), (_, zoom), (_, mute), (_, select), (_, next), (_, previous), (_, kept), (_, stop), (_, page_up), (_, page_down), (_, scroll_top), (_, scroll_end), (_, quit), (_, quit_now), (_, help)] =
        group;
    // a row that lost its key keeps its slot, so row n stays row n
    let rows = numbered
        .into_iter()
        .map(|key| kept.contains(&key).then_some(key))
        .collect();

    // a live instrument with no way to silence a stuck note is a trap, and
    // quitting is the only other recovery
    if stop.is_empty() {
        return Err(ErrorKind::NoStopKey.into());
    }
    // signals aside, a key is the only way out of the TUI
    if quit.is_empty() && quit_now.is_empty() {
        return Err(ErrorKind::NoQuitKey.into());
    }
    // the others may be empty; a layout without help leaves it unreachable

    // a control is checked before a note, so a key bound to both never
    // plays its note
    for (what, keys) in [
        ("layout.octave_up", &octave_up),
        ("layout.octave_down", &octave_down),
        ("layout.stop", &stop),
        ("layout.page_up", &page_up),
        ("layout.page_down", &page_down),
        ("layout.scroll_top", &scroll_top),
        ("layout.scroll_end", &scroll_end),
        ("layout.help", &help),
        ("layout.quit", &quit),
        ("layout.quit_now", &quit_now),
    ] {
        for key in keys {
            if let Key::Char(ch) = key {
                if let Some(&note) = notes.get(ch) {
                    return Err(ErrorKind::KeyConflict {
                        what,
                        key: *ch,
                        note,
                    }
                    .into());
                }
            }
        }
    }

    // gate, both thresholds, velocity, and octave ranges: schema::KEYBOARD

    Ok(Keymap {
        notes,
        name: layout.name,
        note_rows: layout.note_rows,
        octave_up,
        octave_down,
        stop,
        page_up,
        page_down,
        scroll_top,
        scroll_end,
        help,
        navigate: Navigate {
            left,
            down,
            up,
            right,
            instrument,
            oscilloscope,
            spectrum,
            peak,
            peak_history,
            tuner,
            diagnostics,
            verbosity,
            zoom,
            mute,
            select,
            next,
            previous,
            rows,
        },
        quit,
        quit_now,
        gate: std::time::Duration::from_secs_f64(config.gate_ms / 1000.0),
        autorepeat: std::time::Duration::from_secs_f64(config.autorepeat_ms / 1000.0),
        doubletap: std::time::Duration::from_secs_f64(config.doubletap_ms / 1000.0),
        velocity: config.velocity,
        octave: config.octave,
        octave_low: config.octave_low,
        octave_high: config.octave_high,
        // filled from the keyboard's connections once instruments are baked
        instruments: Vec::new(),
    })
}

/// Leaves each key with one of `controls`, named as the keyboard options
/// name them: a binding the scene `set` takes its key from a default one,
/// and a warning says so. Two the scene set, or two defaults, on one key
/// is an error.
fn once_each<const N: usize>(
    controls: &mut [(&'static str, Vec<Key>); N],
    set: impl Fn(&str) -> bool,
) -> Result<Vec<DiagnosticKind>, Error> {
    let mut warnings = Vec::new();
    for first in 0..N {
        for second in first + 1..N {
            let shared: Vec<Key> = controls[first]
                .1
                .iter()
                .filter(|key| controls[second].1.contains(key))
                .copied()
                .collect();
            for key in shared {
                let (written, default) = match (set(controls[first].0), set(controls[second].0)) {
                    (true, false) => (first, second),
                    (false, true) => (second, first),
                    _ => {
                        return Err(ErrorKind::KeyBoundTwice {
                            key: key.name(),
                            first: controls[first].0,
                            second: controls[second].0,
                        }
                        .into())
                    }
                };
                let loses = &mut controls[default].1;
                loses.retain(|bound| *bound != key);
                let left = loses.iter().map(|key| key.name()).collect();
                warnings.push(DiagnosticKind::KeyTaken {
                    key: key.name(),
                    written: controls[written].0,
                    default: controls[default].0,
                    left,
                });
            }
        }
    }
    Ok(warnings)
}

/// Checks each entry of `notes`: one character to one MIDI note. A
/// key event carries a single character, so a longer string could never
/// be pressed.
fn notes(raw: HashMap<String, f64>) -> Result<HashMap<char, u8>, Error> {
    let mut notes = HashMap::with_capacity(raw.len());
    for (key, note) in raw {
        let mut chars = key.chars();
        let (Some(ch), None) = (chars.next(), chars.next()) else {
            return Err(ErrorKind::NoteKey { key }.into());
        };
        let Some(note) = super::schema::midi_note(note) else {
            return Err(ErrorKind::NoteRange { key, value: note }.into());
        };
        notes.insert(ch, note);
    }
    Ok(notes)
}

/// Parses a binding from the keymap. A single character is that key; anything
/// longer is a name, because keys like backspace have no character to write.
pub(super) fn binding(name: &str) -> Option<Key> {
    let mut chars = name.chars();
    if let (Some(ch), None) = (chars.next(), chars.next()) {
        return Some(Key::Char(ch));
    }
    let lower = name.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("ctrl-") {
        let mut chars = rest.chars();
        if let (Some(ch), None) = (chars.next(), chars.next()) {
            return Some(Key::Ctrl(ch));
        }
        return None;
    }
    Some(match lower.as_str() {
        "backspace" => Key::Backspace,
        "delete" => Key::Delete,
        "enter" | "return" => Key::Enter,
        "tab" => Key::Tab,
        "backtab" => Key::BackTab,
        "space" => Key::Char(' '),
        "esc" | "escape" => Key::Esc,
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        _ => return None,
    })
}
