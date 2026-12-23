//! Every value Rust reads from Lua, declared once: its fields, their types,
//! and the ranges they may take.
//!
//! Defaults live in Lua, most as `settings.lua`'s `*_default` settings; this decides
//! only what is valid. A scene can override any Lua module, so Lua may
//! choose a value but Rust says whether it is allowed.

use super::error::PathSegment;
use super::{field, Error, ErrorKind};

#[derive(Clone, Copy)]
enum Ty {
    Number,
    /// a number with no fractional part
    Integer,
    Function,
    Table,
    Text,
    /// a `daw.osc`, whose stamp the structure walk checks
    Osc,
    /// a `daw.lfo`, whose stamp the structure walk checks
    Lfo,
    /// one of a fixed set of constants on `daw`, which the loader matches
    /// by identity and names when it does not
    Constant,
    Boolean,
    /// a name or `#rrggbb`, checked once read, an xterm-256 index, or a
    /// color of a theme's palette
    Color,
}

impl Ty {
    fn name(self) -> &'static str {
        match self {
            Self::Number => "a number",
            Self::Integer => "a whole number",
            Self::Function => "a function",
            Self::Table => "a table",
            Self::Text => "a string",
            Self::Osc => "a daw.osc({…})",
            Self::Lfo => "a daw.lfo({…})",
            Self::Constant => "a constant on daw",
            Self::Boolean => "true or false",
            Self::Color => "a color name, an index 0 to 255, \"#rrggbb\", or a palette color",
        }
    }
}

/// The values a number may take. Bounds are inclusive unless named `Above` or `Below`.
#[derive(Clone, Copy)]
enum Bound {
    Any,
    AtLeast(f64),
    Above(f64),
    Below(f64),
    Between(f64, f64),
}

/// `value` as a MIDI note, if it is a whole number in range.
pub(super) fn midi_note(value: f64) -> Option<u8> {
    (value.fract() == 0.0 && bound::NOTE.holds(value)).then_some(value as u8)
}

impl Bound {
    fn holds(self, value: f64) -> bool {
        value.is_finite()
            && match self {
                Self::Any => true,
                Self::AtLeast(low) => value >= low,
                Self::Above(low) => value > low,
                Self::Below(high) => value < high,
                Self::Between(low, high) => (low..=high).contains(&value),
            }
    }

    fn describe(self) -> String {
        match self {
            Self::Any => "finite".to_string(),
            Self::AtLeast(low) => format!("at least {low}"),
            Self::Above(low) => format!("above {low}"),
            Self::Below(high) => format!("below {high}"),
            Self::Between(low, high) => format!("{low} to {high}"),
        }
    }
}

/// Bounds a constructor's field and the setting that fills it in share.
mod bound {
    use super::Bound;
    pub(super) const BPM: Bound = Bound::Above(0.0);
    // a pool of zero voices could never sound
    pub(super) const VOICE_COUNT: Bound = Bound::AtLeast(1.0);
    pub(super) const DURATION: Bound = Bound::Above(0.0);
    pub(super) const VELOCITY: Bound = Bound::Between(1.0, 127.0);
    pub(super) const DIVISION: Bound = Bound::Above(0.0);
    pub(super) const LOOP: Bound = Bound::AtLeast(1.0);
    pub(super) const RATE: Bound = Bound::AtLeast(0.0);
    // position's units
    pub(super) const DEPTH: Bound = Bound::Between(0.0, 1.0);
    // a zero gate would end each note on the poll after it starts
    pub(super) const GATE: Bound = Bound::Above(0.0);
    // zero turns autorepeat detection off
    pub(super) const AUTOREPEAT_THRESHOLD: Bound = Bound::AtLeast(0.0);
    // zero turns the double tap off; past a second it is two taps
    pub(super) const DOUBLETAP_THRESHOLD: Bound = Bound::Between(0.0, 1000.0);
    // past 10 octaves every shift leaves MIDI's note range
    pub(super) const OCTAVE: Bound = Bound::Between(-10.0, 10.0);
    pub(super) const OCTAVE_SPAN: Bound = Bound::Between(0.0, 10.0);
    // 8192 points of f32 is 32 KB, an L1 data cache, and with MAX_WAVES an
    // 8 MB table; below 256 a cycle's shape blurs
    pub(super) const TABLE_SIZE: Bound = Bound::Between(256.0, 8192.0);
    pub(super) const CURVE_POINTS: Bound = Bound::Between(16.0, 8192.0);
    // ms; under 1 a jump clicks or zippers, past 50 the change lags audibly
    pub(super) const STEAL_GLIDE: Bound = Bound::Between(1.0, 50.0);
    pub(super) const CUTOFF_GLIDE: Bound = Bound::Between(1.0, 100.0);
    // ms; shorter clicks, longer lags the key
    pub(super) const MUTE_FADE: Bound = Bound::Between(0.1, 100.0);
    pub(super) const NOTE: Bound = Bound::Between(0.0, 127.0);
    // past MIDI's whole range every note it plays is silent
    pub(super) const TRANSPOSITION: Bound = Bound::Between(-127.0, 127.0);
    // an xterm-256 index
    pub(super) const COLOR: Bound = Bound::Between(0.0, 255.0);
}

pub(super) struct Field {
    name: &'static str,
    ty: Ty,
    bound: Bound,
    required: bool,
}

const fn field(name: &'static str, ty: Ty, bound: Bound) -> Field {
    Field {
        name,
        ty,
        bound,
        required: true,
    }
}

const fn optional(name: &'static str, ty: Ty, bound: Bound) -> Field {
    Field {
        name,
        ty,
        bound,
        required: false,
    }
}

pub(super) struct Schema {
    what: &'static str,
    fields: &'static [Field],
}

pub(super) const ENVELOPE: Schema = Schema {
    what: "envelope",
    fields: &[
        field(field::ATTACK, Ty::Number, Bound::AtLeast(0.0)),
        field(field::ATTACK_CURVE, Ty::Function, Bound::Any),
        field(field::DECAY, Ty::Number, Bound::AtLeast(0.0)),
        field(field::DECAY_CURVE, Ty::Function, Bound::Any),
        field(field::SUSTAIN, Ty::Number, Bound::Between(0.0, 1.0)),
        field(field::RELEASE, Ty::Number, Bound::AtLeast(0.0)),
        field(field::RELEASE_CURVE, Ty::Function, Bound::Any),
    ],
};

pub(super) const INSTRUMENT: Schema = Schema {
    what: "instrument",
    fields: &[
        // a label for reports only
        optional(field::NAME, Ty::Text, Bound::Any),
        field(field::OSCILLATOR, Ty::Osc, Bound::Any),
        field(field::ENVELOPE, Ty::Table, Bound::Any),
        field(field::VOICE_COUNT, Ty::Integer, bound::VOICE_COUNT),
        field(field::TRANSPOSITION, Ty::Integer, bound::TRANSPOSITION),
    ],
};

pub(super) const CONFIG: Schema = Schema {
    what: "settings.lua",
    // every field optional: the built-in file supplies what a user's leaves out
    fields: &[
        // a release, parsed once read
        optional(field::VERSION, Ty::Text, Bound::Any),
        optional(field::BUFFER, Ty::Table, Bound::Any),
        // "" falls through to the next editor in line
        optional(field::EDITOR, Ty::Text, Bound::Any),
        // faster costs a folder listing each time; slower leaves completion stale
        optional(field::INDEX_POLL, Ty::Number, Bound::Between(50.0, 60000.0)),
        optional(field::INPUT, Ty::Table, Bound::Any),
        optional(field::WATCHDOG, Ty::Table, Bound::Any),
        optional(field::TUI, Ty::Table, Bound::Any),
        optional(field::LOG, Ty::Table, Bound::Any),
        optional(field::SCENE, Ty::Table, Bound::Any),
        optional(field::INSTRUMENT, Ty::Table, Bound::Any),
        optional(field::NOTE, Ty::Table, Bound::Any),
        optional(field::SEQUENCE, Ty::Table, Bound::Any),
        optional(field::LFO, Ty::Table, Bound::Any),
        optional(field::OSC, Ty::Table, Bound::Any),
        optional(field::FILTER, Ty::Table, Bound::Any),
        optional(field::WAVE_GROUP, Ty::Table, Bound::Any),
        optional(field::SLOPE, Ty::Table, Bound::Any),
    ],
};

pub(super) const CONFIG_WAVE: Schema = Schema {
    what: "settings.lua wave",
    fields: &[optional(field::TABLE_SIZE, Ty::Integer, bound::TABLE_SIZE)],
};

pub(super) const CONFIG_SLOPE: Schema = Schema {
    what: "settings.lua slope",
    fields: &[optional(field::POINTS, Ty::Integer, bound::CURVE_POINTS)],
};

pub(super) const CONFIG_KEYBOARD: Schema = Schema {
    what: "settings.lua input.keyboard",
    fields: &[
        optional(field::VELOCITY_DEFAULT, Ty::Integer, bound::VELOCITY),
        optional(field::GATE_DEFAULT, Ty::Number, bound::GATE),
        optional(
            field::AUTOREPEAT_THRESHOLD_DEFAULT,
            Ty::Number,
            bound::AUTOREPEAT_THRESHOLD,
        ),
        optional(
            field::DOUBLETAP_THRESHOLD_DEFAULT,
            Ty::Number,
            bound::DOUBLETAP_THRESHOLD,
        ),
        optional(field::OCTAVE_DEFAULT, Ty::Integer, bound::OCTAVE),
        optional(field::OCTAVE_LOW_DEFAULT, Ty::Integer, bound::OCTAVE_SPAN),
        optional(field::OCTAVE_HIGH_DEFAULT, Ty::Integer, bound::OCTAVE_SPAN),
    ],
};

pub(super) const CONFIG_SCENE: Schema = Schema {
    what: "settings.lua scene",
    fields: &[optional(field::BPM_DEFAULT, Ty::Number, bound::BPM)],
};

pub(super) const CONFIG_INSTRUMENT: Schema = Schema {
    what: "settings.lua instrument",
    fields: &[
        optional(field::VOICE_COUNT_DEFAULT, Ty::Integer, bound::VOICE_COUNT),
        optional(field::STEAL_GLIDE, Ty::Number, bound::STEAL_GLIDE),
        // 0 would warn on every scene that plays a note
        optional(field::COUNT_WARN, Ty::Integer, Bound::AtLeast(1.0)),
    ],
};

pub(super) const CONFIG_NOTE: Schema = Schema {
    what: "settings.lua note",
    fields: &[
        optional(field::DURATION_DEFAULT, Ty::Number, bound::DURATION),
        optional(field::VELOCITY_DEFAULT, Ty::Integer, bound::VELOCITY),
    ],
};

pub(super) const CONFIG_SEQUENCE: Schema = Schema {
    what: "settings.lua sequence",
    fields: &[
        optional(field::DIVISION_DEFAULT, Ty::Number, bound::DIVISION),
        optional(field::LOOP_DEFAULT, Ty::Integer, bound::LOOP),
    ],
};

pub(super) const CONFIG_LFO: Schema = Schema {
    what: "settings.lua lfo",
    fields: &[optional(field::RATE_DEFAULT, Ty::Number, bound::RATE)],
};

pub(super) const CONFIG_OSC: Schema = Schema {
    what: "settings.lua osc",
    fields: &[optional(field::POSITION_MOD, Ty::Table, Bound::Any)],
};

pub(super) const CONFIG_POSITION_MOD: Schema = Schema {
    what: "settings.lua osc position_mod",
    fields: &[optional(field::DEPTH_DEFAULT, Ty::Number, bound::DEPTH)],
};

pub(super) const CONFIG_FILTER: Schema = Schema {
    what: "settings.lua filter",
    fields: &[
        // the range the filter reader checks; gain need only be finite
        optional(
            field::RESONANCE_DEFAULT,
            Ty::Number,
            Bound::Between(0.0, 1.0),
        ),
        optional(field::GAIN_DEFAULT, Ty::Number, Bound::Any),
        optional(field::CUTOFF_GLIDE, Ty::Number, bound::CUTOFF_GLIDE),
    ],
};

pub(super) const CONFIG_INPUT: Schema = Schema {
    what: "settings.lua input",
    fields: &[
        // fewer slots than a chord's worth of events would drop keys
        optional(field::QUEUE, Ty::Integer, Bound::AtLeast(16.0)),
        optional(field::KEYBOARD, Ty::Table, Bound::Any),
        optional(field::AUDIO, Ty::Table, Bound::Any),
    ],
};

pub(super) const CONFIG_INPUT_AUDIO: Schema = Schema {
    what: "settings.lua input.audio",
    fields: &[
        // 0 is every channel; the device's channel count is checked when
        // it opens
        optional(field::CHANNEL, Ty::Integer, Bound::Between(0.0, 64.0)),
    ],
};

pub(super) const CONFIG_BUFFER: Schema = Schema {
    what: "settings.lua buffer",
    fields: &[
        // 0 leaves it to the platform; the device decides the upper limit,
        // checked when it opens
        optional(field::SIZE, Ty::Integer, Bound::AtLeast(0.0)),
        optional(field::FIXED, Ty::Boolean, Bound::Any),
        optional(field::MAX, Ty::Integer, Bound::Between(16.0, 16_384.0)),
        optional(
            field::FALLBACK_FACTOR,
            Ty::Integer,
            Bound::Between(2.0, 8.0),
        ),
        optional(field::MUTE_FADE, Ty::Number, bound::MUTE_FADE),
    ],
};

pub(super) const CONFIG_WATCHDOG: Schema = Schema {
    what: "settings.lua watchdog",
    fields: &[
        // ms; shorter would reopen a stream that is only late
        optional(
            field::THRESHOLD_MS,
            Ty::Number,
            Bound::Between(50.0, 60_000.0),
        ),
        optional(
            field::THRESHOLD_BUFFERS,
            Ty::Integer,
            Bound::Between(1.0, 1024.0),
        ),
        optional(field::STRICT, Ty::Boolean, Bound::Any),
        // ms; shorter would hammer a device that is failing
        optional(field::RETRY_MS, Ty::Number, Bound::Between(10.0, 600_000.0)),
    ],
};

pub(super) const CONFIG_LOG: Schema = Schema {
    what: "settings.lua log",
    fields: &[
        optional(field::LEVEL, Ty::Constant, Bound::Any),
        // a year
        optional(field::AGE, Ty::Integer, Bound::Between(0.0, 8_760.0)),
        // KiB; 1 GiB
        optional(field::SIZE, Ty::Integer, Bound::Between(0.0, 1_048_576.0)),
        optional(field::STRICT, Ty::Boolean, Bound::Any),
    ],
};

pub(super) const CONFIG_TUI: Schema = Schema {
    what: "settings.lua tui",
    fields: &[
        // ms; 0 would spin, and a second between key reads is unusable
        optional(field::POLL, Ty::Number, Bound::Between(1.0, 1000.0)),
        optional(field::METER_HOLD, Ty::Number, Bound::AtLeast(0.0)),
        // the fall rate divides by it
        optional(field::METER_FALL, Ty::Number, Bound::Above(0.0)),
        // the meter's scale divides by it, and 0 dB is full scale
        optional(field::METER_FLOOR, Ty::Number, Bound::Below(0.0)),
        optional(field::METER_LATENCY, Ty::Table, Bound::Any),
        optional(field::METER_FPS, Ty::Table, Bound::Any),
        // one ring per producing thread, allocated when the stream opens;
        // a full ring loses the record, never the count
        optional(field::FAULTS, Ty::Integer, Bound::Between(1.0, 65536.0)),
        optional(field::SOURCE, Ty::Table, Bound::Any),
        optional(field::SCOPE, Ty::Table, Bound::Any),
        optional(field::SPECTRUM, Ty::Table, Bound::Any),
        optional(field::LOG, Ty::Table, Bound::Any),
        optional(field::KEYBOARD, Ty::Table, Bound::Any),
        optional(field::MONITOR, Ty::Table, Bound::Any),
        optional(field::FOOTER, Ty::Table, Bound::Any),
        optional(field::DIAGNOSTICS, Ty::Table, Bound::Any),
        optional(field::UNMUTE_AUTO, Ty::Boolean, Bound::Any),
        optional(field::UNMUTE_WARN, Ty::Boolean, Bound::Any),
        optional(field::MODE, Ty::Table, Bound::Any),
        optional(field::SHORTCUT, Ty::Table, Bound::Any),
        optional(field::GRAPH, Ty::Table, Bound::Any),
        optional(field::METER, Ty::Table, Bound::Any),
        optional(field::POPUP, Ty::Table, Bound::Any),
        optional(field::COLOR, Ty::Table, Bound::Any),
    ],
};

pub(super) const CONFIG_TUI_COLOR: Schema = Schema {
    what: "settings.lua tui color",
    fields: &[optional(field::BACKGROUND, Ty::Color, bound::COLOR)],
};

pub(super) const CONFIG_MODE: Schema = Schema {
    what: "settings.lua tui mode",
    fields: &[optional(field::COLOR, Ty::Table, Bound::Any)],
};

pub(super) const CONFIG_MODE_COLOR: Schema = Schema {
    what: "settings.lua tui mode color",
    fields: &[
        optional(field::NAVIGATE, Ty::Color, bound::COLOR),
        optional(field::INSTRUMENT, Ty::Color, bound::COLOR),
    ],
};

pub(super) const CONFIG_SHORTCUT: Schema = Schema {
    what: "settings.lua tui shortcut",
    fields: &[optional(field::COLOR, Ty::Color, bound::COLOR)],
};

pub(super) const CONFIG_GRAPH: Schema = Schema {
    what: "settings.lua tui graph",
    fields: &[optional(field::COLOR, Ty::Table, Bound::Any)],
};

pub(super) const CONFIG_GRAPH_COLOR: Schema = Schema {
    what: "settings.lua tui graph color",
    fields: &[optional(field::INACTIVE, Ty::Color, bound::COLOR)],
};

pub(super) const CONFIG_METER: Schema = Schema {
    what: "settings.lua tui meter",
    fields: &[optional(field::COLOR, Ty::Table, Bound::Any)],
};

pub(super) const CONFIG_METER_COLOR: Schema = Schema {
    what: "settings.lua tui meter color",
    fields: &[
        optional(field::OK, Ty::Color, bound::COLOR),
        optional(field::WARN, Ty::Color, bound::COLOR),
        optional(field::DANGER, Ty::Color, bound::COLOR),
        optional(field::INACTIVE, Ty::Color, bound::COLOR),
        optional(field::MAX, Ty::Color, bound::COLOR),
    ],
};

pub(super) const CONFIG_POPUP: Schema = Schema {
    what: "settings.lua tui popup",
    fields: &[optional(field::COLOR, Ty::Table, Bound::Any)],
};

pub(super) const CONFIG_POPUP_COLOR: Schema = Schema {
    what: "settings.lua tui popup color",
    fields: &[
        optional(field::BORDER, Ty::Color, bound::COLOR),
        optional(field::BACKGROUND, Ty::Color, bound::COLOR),
        optional(field::KEY, Ty::Color, bound::COLOR),
        optional(field::TEXT, Ty::Color, bound::COLOR),
        optional(field::SHADOW, Ty::Color, bound::COLOR),
        optional(field::UNDER, Ty::Color, bound::COLOR),
    ],
};

pub(super) const CONFIG_LOG_COLOR: Schema = Schema {
    what: "settings.lua tui log color",
    fields: &[
        optional(field::ERROR, Ty::Color, bound::COLOR),
        optional(field::WARN, Ty::Color, bound::COLOR),
        optional(field::INFO, Ty::Color, bound::COLOR),
        optional(field::DEBUG, Ty::Color, bound::COLOR),
        optional(field::TRACE, Ty::Color, bound::COLOR),
        optional(field::INACTIVE, Ty::Color, bound::COLOR),
    ],
};

pub(super) const CONFIG_GAIN: Schema = Schema {
    what: "settings.lua tui monitor gain",
    fields: &[optional(field::COLOR, Ty::Table, Bound::Any)],
};

pub(super) const CONFIG_GAIN_COLOR: Schema = Schema {
    what: "settings.lua tui monitor gain color",
    fields: &[
        optional(field::ACTIVE, Ty::Color, bound::COLOR),
        optional(field::WARN, Ty::Color, bound::COLOR),
        optional(field::CLIP, Ty::Color, bound::COLOR),
        optional(field::MUTED, Ty::Color, bound::COLOR),
        optional(field::FLOOR, Ty::Color, bound::COLOR),
    ],
};

pub(super) const CONFIG_MONITOR_SCOPE: Schema = Schema {
    what: "settings.lua tui monitor scope",
    fields: &[optional(field::COLOR, Ty::Table, Bound::Any)],
};

pub(super) const CONFIG_SCOPE_COLOR: Schema = Schema {
    what: "settings.lua tui monitor scope color",
    fields: &[
        optional(field::ACTIVE, Ty::Color, bound::COLOR),
        optional(field::MUTED, Ty::Color, bound::COLOR),
        optional(field::GRID, Ty::Color, bound::COLOR),
    ],
};

pub(super) const CONFIG_MONITOR_SPECTRUM: Schema = Schema {
    what: "settings.lua tui monitor spectrum",
    fields: &[optional(field::COLOR, Ty::Table, Bound::Any)],
};

pub(super) const CONFIG_SPECTRUM_COLOR: Schema = Schema {
    what: "settings.lua tui monitor spectrum color",
    fields: &[
        optional(field::ACTIVE, Ty::Color, bound::COLOR),
        optional(field::MUTED, Ty::Color, bound::COLOR),
    ],
};

pub(super) const CONFIG_MONITOR: Schema = Schema {
    what: "settings.lua tui monitor",
    fields: &[
        // ms; past two seconds a reading is stale long before the next
        optional(
            field::TUNER_INTERVAL,
            Ty::Number,
            Bound::Between(0.0, 2000.0),
        ),
        // Hz. Below 10 the window grows past what a frame can correlate;
        // above 5000 a period spans too few samples at 44.1 kHz
        optional(field::TUNER_LOW, Ty::Number, Bound::Between(10.0, 5000.0)),
        optional(field::TUNER_HIGH, Ty::Number, Bound::Between(10.0, 5000.0)),
        optional(field::SHOW, Ty::Table, Bound::Any),
        optional(field::GAIN, Ty::Table, Bound::Any),
        optional(field::SCOPE, Ty::Table, Bound::Any),
        optional(field::SPECTRUM, Ty::Table, Bound::Any),
    ],
};

pub(super) const CONFIG_MONITOR_SHOW: Schema = Schema {
    what: "settings.lua tui monitor show",
    fields: &[
        // daw.monitor lists, checked once read
        optional(field::VOICE, Ty::Table, Bound::Any),
        optional(field::THROUGH, Ty::Table, Bound::Any),
        optional(field::OUT, Ty::Table, Bound::Any),
    ],
};

pub(super) const CONFIG_FOOTER: Schema = Schema {
    what: "settings.lua tui footer",
    fields: &[
        // ms; 0 clears it at once
        optional(field::FADE, Ty::Number, Bound::Between(0.0, 60_000.0)),
        optional(field::FLASH, Ty::Number, Bound::Between(0.0, 60_000.0)),
        // a phase of 0 would never end
        optional(field::BLINK, Ty::Number, Bound::Between(1.0, 60_000.0)),
    ],
};

pub(super) const CONFIG_DIAGNOSTICS: Schema = Schema {
    what: "settings.lua tui diagnostics",
    fields: &[optional(field::VISIBLE, Ty::Boolean, Bound::Any)],
};

pub(super) const CONFIG_TUI_KEYBOARD: Schema = Schema {
    what: "settings.lua tui keyboard",
    fields: &[
        // the view carries at most `input::keyboard::HELD`
        optional(field::NOTES, Ty::Integer, Bound::Between(1.0, 16.0)),
    ],
};

pub(super) const CONFIG_TUI_LOG: Schema = Schema {
    what: "settings.lua tui log",
    fields: &[
        optional(field::ROWS, Ty::Integer, Bound::Between(1.0, 64.0)),
        // allocated when the TUI starts and drained every redraw; a full
        // queue loses the event, never the count
        optional(field::QUEUE, Ty::Integer, Bound::Between(1.0, 65536.0)),
        // kept to scroll back through, allocated as it fills
        optional(field::HISTORY, Ty::Integer, Bound::Between(1.0, 65536.0)),
        optional(field::COLOR, Ty::Table, Bound::Any),
    ],
};

pub(super) const CONFIG_SOURCE: Schema = Schema {
    what: "settings.lua tui source",
    fields: &[
        // ms; one ring per stream, allocated when the session opens and
        // drained every redraw, so it needs only outlast a slow frame
        optional(field::TEE, Ty::Number, Bound::Between(1.0, 10_000.0)),
    ],
};

pub(super) const CONFIG_SCOPE: Schema = Schema {
    what: "settings.lua tui scope",
    fields: &[
        // ms; allocated once, and searched for a trigger every redraw
        optional(field::HISTORY, Ty::Number, Bound::Between(1.0, 10_000.0)),
        // a window shorter than a quarter cycle shows no shape
        optional(field::CYCLES, Ty::Number, Bound::Between(0.25, 64.0)),
    ],
};

pub(super) const CONFIG_SPECTRUM: Schema = Schema {
    what: "settings.lua tui spectrum",
    fields: &[
        // transformed every redraw on the UI thread; that it is a power of
        // two is checked once read
        optional(field::SIZE, Ty::Integer, Bound::Between(256.0, 32_768.0)),
        // the spectrum's scale divides by it, and 0 dB is full scale
        optional(field::FLOOR, Ty::Number, Bound::Below(0.0)),
        // both panes keep at least a row
        optional(field::HEIGHT, Ty::Number, Bound::Between(1.0, 99.0)),
    ],
};

pub(super) const CONFIG_LATENCY: Schema = Schema {
    what: "settings.lua tui meter_latency",
    fields: &[
        optional(field::WINDOW, Ty::Number, Bound::Above(0.0)),
        // one ring, allocated when the session opens; the view drains it
        // every frame, so far fewer than the maximum are ever waiting
        optional(field::RECORDS, Ty::Integer, Bound::Between(1.0, 65536.0)),
        // the log scale divides by both ends; their order is checked once
        // both are known
        optional(field::FLOOR, Ty::Number, Bound::Above(0.0)),
        optional(field::CEIL, Ty::Number, Bound::Above(0.0)),
        optional(field::INPUT, Ty::Table, Bound::Any),
        optional(field::MIDI, Ty::Table, Bound::Any),
        optional(field::RENDER, Ty::Table, Bound::Any),
        optional(field::OUTPUT, Ty::Table, Bound::Any),
        optional(field::TOTAL, Ty::Table, Bound::Any),
    ],
};

/// A stage's budget in ms, or the view's frame rate thresholds. Their
/// order is checked once both are known, since it differs between them.
pub(super) const CONFIG_BUDGET: Schema = Schema {
    what: "settings.lua budget",
    fields: &[
        optional(field::WARN, Ty::Number, Bound::AtLeast(0.0)),
        optional(field::DANGER, Ty::Number, Bound::AtLeast(0.0)),
    ],
};

pub(super) const KEYBOARD: Schema = Schema {
    what: "keyboard",
    fields: &[
        // its name, notes, and control keys are checked by keymap
        field(field::LAYOUT, Ty::Table, Bound::Any),
        field(field::GATE, Ty::Number, bound::GATE),
        field(
            field::AUTOREPEAT_THRESHOLD,
            Ty::Number,
            bound::AUTOREPEAT_THRESHOLD,
        ),
        field(
            field::DOUBLETAP_THRESHOLD,
            Ty::Number,
            bound::DOUBLETAP_THRESHOLD,
        ),
        // 0 is MIDI's note-off spelled as a note-on; above 127 is not MIDI
        field(field::VELOCITY, Ty::Integer, bound::VELOCITY),
        field(field::OCTAVE, Ty::Integer, bound::OCTAVE),
        field(field::OCTAVE_LOW, Ty::Integer, bound::OCTAVE_SPAN),
        field(field::OCTAVE_HIGH, Ty::Integer, bound::OCTAVE_SPAN),
        // listed as accepted; Lua plays it into the layout and clears it
        optional(field::KEY, Ty::Table, Bound::Any),
    ],
};

pub(super) const MIDI: Schema = Schema {
    what: "midi",
    fields: &[
        // its kind is checked by the structure walk
        field(field::DEVICE, Ty::Table, Bound::Any),
        // MIDI's own 16, as its players number them
        optional(field::CHANNEL, Ty::Integer, Bound::Between(1.0, 16.0)),
        // piano, every key as pressed; nothing in it is read
        field(field::LAYOUT, Ty::Table, Bound::Any),
    ],
};

/// A `daw.input.midi.device({ name })`; `device.auto` is known by
/// identity and never checked here.
pub(super) const DEVICE: Schema = Schema {
    what: "device",
    fields: &[field(field::NAME, Ty::Text, Bound::Any)],
};

/// The table `daw.sequence` builds, not the one a scene passes it: the
/// Lua constructor checks its own input's field names.
pub(super) const SEQUENCE: Schema = Schema {
    what: "sequence",
    fields: &[
        field(field::DIVISION, Ty::Number, bound::DIVISION),
        field(field::STEPS, Ty::Table, Bound::Any),
        // each step's, checked by `divisions`
        field(field::DIVISIONS, Ty::Table, Bound::Any),
        field(field::CHAIN, Ty::Integer, Bound::AtLeast(0.0)),
        field(field::LOOP, Ty::Integer, bound::LOOP),
    ],
};

/// What a file returns. Each field's kind is checked by the structure walk.
pub(super) const SCENE: Schema = Schema {
    what: "scene",
    fields: &[
        field(field::BPM, Ty::Number, bound::BPM),
        optional(field::PLAY, Ty::Table, Bound::Any),
        optional(field::INPUT, Ty::Table, Bound::Any),
        field(field::TUNING, Ty::Table, Bound::Any),
        optional(field::FILTER, Ty::Table, Bound::Any),
        optional(field::KEY, Ty::Table, Bound::Any),
        // checked once the instruments are baked
        optional(field::SHOW, Ty::Table, Bound::Any),
    ],
};

/// A scene's `daw.key`; its scale's shape is checked as it is built.
pub(super) const KEY: Schema = Schema {
    what: "key",
    fields: &[
        field(field::SCALE, Ty::Table, Bound::Any),
        field(field::TONIC, Ty::Integer, bound::NOTE),
        optional(field::SPELLED, Ty::Constant, Bound::Any),
    ],
};

/// A `daw.tuning`, as its constructor fills it. Its temperament's kind is
/// checked by the structure walk.
pub(super) const TUNING: Schema = Schema {
    what: "tuning",
    fields: &[
        field(field::TEMPERAMENT, Ty::Table, Bound::Any),
        field(field::REFERENCE, Ty::Table, Bound::Any),
        optional(field::ROOT, Ty::Integer, bound::NOTE),
    ],
};

/// A tuning's `reference`, a plain table.
pub(super) const REFERENCE: Schema = Schema {
    what: "tuning.reference",
    fields: &[
        field(field::NOTE, Ty::Integer, bound::NOTE),
        field(field::HZ, Ty::Number, Bound::Above(0.0)),
    ],
};

pub(super) const TEMPERAMENT: Schema = Schema {
    what: "temperament",
    fields: &[field(field::RATIOS, Ty::Table, Bound::Any)],
};

/// A checked temperament's ratios: a list of at least the root, 1, and
/// the period, each above 0.
pub(super) fn ratios(temperament: &mlua::Table) -> Result<Vec<f64>, Error> {
    let at = super::structure::made_at(temperament)?;
    let failed = |kind: ErrorKind| {
        Error::named(kind, TEMPERAMENT.what, at.as_deref())
            .under(PathSegment::Field(field::RATIOS.to_string()))
    };
    let ratios = numbers(temperament, field::RATIOS, Bound::Above(0.0), &failed)?;
    if ratios.len() < 2 {
        return Err(failed(ErrorKind::TemperamentSteps {
            count: ratios.len(),
        }));
    }
    if ratios[0] != 1.0 {
        return Err(failed(ErrorKind::TemperamentRoot { ratio: ratios[0] }));
    }
    Ok(ratios)
}

/// A checked sequence's division for each of its `steps`.
pub(super) fn divisions(sequence: &mlua::Table, steps: usize) -> Result<Vec<f64>, Error> {
    let at = super::structure::made_at(sequence)?;
    let failed = |kind: ErrorKind| {
        Error::named(kind, SEQUENCE.what, at.as_deref())
            .under(PathSegment::Field(field::DIVISIONS.to_string()))
    };
    let divisions = numbers(sequence, field::DIVISIONS, bound::DIVISION, &failed)?;
    if divisions.len() < steps {
        let missing = PathSegment::Index(divisions.len() + 1);
        return Err(failed(ErrorKind::MissingField).under(missing));
    }
    Ok(divisions)
}

/// `table[name]`, a list of numbers each within `bound`. `failed` places
/// an error at the list.
fn numbers(
    table: &mlua::Table,
    name: &str,
    bound: Bound,
    failed: &dyn Fn(ErrorKind) -> Error,
) -> Result<Vec<f64>, Error> {
    let list: mlua::Table = table.raw_get(name)?;
    let values = list
        .sequence_values::<mlua::Value>()
        .collect::<mlua::Result<Vec<_>>>()?;
    for pair in list.pairs::<mlua::Value, mlua::Value>() {
        let key = pair?.0;
        // a hole or a name would drop every entry after it unseen
        let listed = matches!(key, mlua::Value::Integer(i) if i >= 1 && i as usize <= values.len());
        if !listed {
            return Err(failed(ErrorKind::NotAList {
                key: key.to_string()?,
            }));
        }
    }
    let mut numbers = Vec::with_capacity(values.len());
    for (i, value) in values.into_iter().enumerate() {
        let entry = |kind| failed(kind).under(PathSegment::Index(i + 1));
        let number = match value {
            mlua::Value::Integer(n) => n as f64,
            mlua::Value::Number(n) => n,
            other => {
                return Err(entry(ErrorKind::WrongType {
                    expected: Ty::Number.name(),
                    got: shown(&other),
                }))
            }
        };
        if !bound.holds(number) {
            return Err(entry(ErrorKind::OutOfRange {
                value: number,
                bound: bound.describe(),
            }));
        }
        numbers.push(number);
    }
    Ok(numbers)
}

/// A `daw.lfo` on `position`, as its constructor and `daw.osc` fill
/// it. `depth` is in position's units, so 0 to 1.
pub(super) const LFO: Schema = Schema {
    what: "lfo",
    fields: &[
        field(field::WAVE, Ty::Function, Bound::Any),
        field(field::RATE, Ty::Number, bound::RATE),
        field(field::DEPTH, Ty::Number, bound::DEPTH),
    ],
};

/// A `daw.lfo` on a frequency such as cutoff. Exactly one depth is
/// given, which the reader checks; past the cutoff's range it clamps.
pub(super) const LFO_FREQUENCY: Schema = Schema {
    what: "lfo",
    fields: &[
        field(field::WAVE, Ty::Function, Bound::Any),
        field(field::RATE, Ty::Number, bound::RATE),
        optional(field::DEPTH_HZ, Ty::Number, Bound::AtLeast(0.0)),
        optional(field::DEPTH_OCTAVES, Ty::Number, Bound::AtLeast(0.0)),
    ],
};

/// A `daw.osc`, as its constructor fills it.
pub(super) const OSC: Schema = Schema {
    what: "osc",
    fields: &[
        field(field::WAVEFORMS, Ty::Table, Bound::Any),
        field(field::SLOPES, Ty::Table, Bound::Any),
        field(field::POSITION, Ty::Number, Bound::Between(0.0, 1.0)),
        optional(field::POSITION_MOD, Ty::Lfo, Bound::Any),
    ],
};

/// One note, as `instrument:note` builds it. Its instrument's kind is
/// checked by the structure walk.
pub(super) const NOTE: Schema = Schema {
    what: "note",
    fields: &[
        field(field::INSTRUMENT, Ty::Table, Bound::Any),
        field(field::NOTE, Ty::Integer, bound::NOTE),
        field(field::DURATION, Ty::Number, bound::DURATION),
        field(field::VELOCITY, Ty::Integer, bound::VELOCITY),
        // the tonic of the key it was played in; none: the scene's
        optional(field::ROOT, Ty::Integer, bound::NOTE),
    ],
};

impl Schema {
    /// Fails on an unknown field, a missing one, a wrong type, or a number
    /// out of range, naming where the value was made when a constructor
    /// stamped it. `name` replaces the schema's own name, as `step 3`.
    pub(super) fn check(&self, table: &mlua::Table, name: Option<&str>) -> Result<(), Error> {
        let at = super::structure::made_at(table)?;
        let failed = |kind: ErrorKind, field: Option<&str>| {
            let made = at.as_deref().filter(|_| name.is_none());
            let error = Error::named(kind, name.unwrap_or(self.what), made);
            match field {
                Some(field) => error.under(PathSegment::Field(field.to_string())),
                None => error,
            }
        };

        for pair in table.pairs::<mlua::Value, mlua::Value>() {
            let (key, _) = pair?;
            // non-string keys are array entries, which these tables never use
            let Some(key) = key.as_string().and_then(|s| s.to_str().ok()) else {
                continue;
            };
            if !self.fields.iter().any(|field| field.name == &*key) {
                return Err(failed(
                    ErrorKind::UnknownField {
                        field: key.to_string(),
                        expected: self.fields.iter().map(|field| field.name).collect(),
                    },
                    None,
                ));
            }
        }

        for field in self.fields {
            let value: mlua::Value = table.raw_get(field.name)?;
            if value.is_nil() {
                if field.required {
                    return Err(failed(ErrorKind::MissingField, Some(field.name)));
                }
                continue;
            }
            let number = match (&value, field.ty) {
                (mlua::Value::Integer(n), Ty::Number | Ty::Integer | Ty::Color) => Some(*n as f64),
                (mlua::Value::Number(n), Ty::Number) => Some(*n),
                (mlua::Value::Number(n), Ty::Integer | Ty::Color) if n.fract() == 0.0 => Some(*n),
                (mlua::Value::Function(_), Ty::Function)
                | (mlua::Value::Table(_), Ty::Table)
                | (mlua::Value::String(_), Ty::Text | Ty::Color)
                | (mlua::Value::Table(_), Ty::Color)
                | (mlua::Value::Boolean(_), Ty::Boolean)
                | (mlua::Value::Table(_), Ty::Osc | Ty::Lfo)
                | (_, Ty::Constant) => None,
                (_, ty) => {
                    return Err(failed(
                        ErrorKind::WrongType {
                            expected: ty.name(),
                            got: shown(&value),
                        },
                        Some(field.name),
                    ))
                }
            };
            if let Some(number) = number {
                if !field.bound.holds(number) {
                    return Err(failed(
                        ErrorKind::OutOfRange {
                            value: number,
                            bound: field.bound.describe(),
                        },
                        Some(field.name),
                    ));
                }
            }
        }
        Ok(())
    }
}

/// A value as an error message shows it: numbers as written, others by type.
pub(super) fn shown(value: &mlua::Value) -> String {
    match value {
        mlua::Value::Integer(n) => n.to_string(),
        mlua::Value::Number(n) => n.to_string(),
        other => format!("a {}", other.type_name()),
    }
}
