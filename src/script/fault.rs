//! Errors the embedded modules raise through `fail(kind, data)`, one
//! variant per kind. A scene never reaches `fail`; its own `error()`
//! stays text.

/// Why stock Lua refused what a scene gave it.
#[derive(Debug, Clone, PartialEq, thiserror::Error, serde::Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
#[non_exhaustive]
pub enum LuaFault {
    #[error("call it on an input with a colon: keys:connect(lead)")]
    ConnectWithDot,

    #[error("connect takes an instrument: keys:connect(lead)")]
    ConnectNotAnInstrument,

    #[error("call it on an instrument with a colon: lead:note(60)")]
    NoteWithDot,

    #[error("a note's options are a table: {{ duration = 1, velocity = 100 }}")]
    NoteOptionsNotATable,

    #[error("a note's options take `duration` and `velocity`")]
    NoteOptionField,

    #[error("notes takes a list of MIDI notes: lead:notes({{ 60, 64, 67 }})")]
    NotesNotAList,

    #[error("keyboard.grid: unknown field '{field}'")]
    GridUnknownField { field: String },

    #[error("keyboard.grid: template is required")]
    GridNoTemplate,

    #[error("keyboard.grid: a template's rows and shifted must have the same number of rows")]
    GridRowCount,

    #[error("keyboard.grid: template row {row} and its shifted form differ in length")]
    GridRowLength { row: usize },

    #[error("keyboard.grid: anchor key '{anchor}' does not appear in the template")]
    GridAnchor { anchor: String },

    #[error("system: `tones` is a whole number above 0, `note` a table, `spell` a function")]
    SystemShape,

    #[error("scale: `system` is a daw.system, `tones` whole numbers rising from 0 below its tones, `nickname` text")]
    ScaleShape,

    #[error("scale: unknown field '{field}'")]
    ScaleUnknownField { field: String },

    #[error("call it on a scale with a colon: daw.scale.ionian:mode(2)")]
    ScaleWithDot,

    #[error("mode takes a degree from 1 to {count}")]
    ModeOutOfRange { count: usize },

    #[error("mode: unknown option '{field}'; it takes `nickname`")]
    ModeUnknownField { field: String },

    #[error("key: `scale` is a daw.scale, `tonic` a note number, `spelled` daw.sharp or daw.flat")]
    KeyShape,

    #[error("key: unknown field '{field}'")]
    KeyUnknownField { field: String },

    #[error("call it on a key with a colon: d:degree(3)")]
    KeyWithDot,

    #[error("transpose takes a whole number of tones: d:transpose(2)")]
    TransposeNotWhole,

    #[error("degree takes a whole number from 1: d:degree(3)")]
    DegreeOutOfRange,

    #[error("spell and name take a note number: d:name(66)")]
    NotANote,

    #[error("'{numeral}' is no chord numeral: V is major, v minor, from I up")]
    ChordNumeral { numeral: String },

    #[error("the key's system has no {quality} triad: add `triads` to it")]
    SystemTriad { quality: String },

    #[error("call it on a chord with a colon: V:over(3)")]
    ChordWithDot,

    /// `count` is the chord's tones; 0 for a chord not yet in a key.
    #[error("over takes a chord tone (1, 3, 5, …) or a chord: V:over(3), iv:over(d:degree(5))")]
    ChordOver { count: usize },

    #[error("call it on an instrument with a colon: clarinet:transpose(-2)")]
    InstrumentWithDot,

    #[error("call it on a sequence with a colon: verse:transpose(2)")]
    SequenceWithDot,

    /// `at` is where the sequence was made.
    #[error(
        "sequence made at {at}: `key` is a {got}; it takes a key: daw.scale.ionian:on(daw.note.C4)"
    )]
    SequenceKey { at: String, got: String },

    /// `at` is where the sequence was made.
    #[error("sequence made at {at} plays daw.chord or daw.degree with no key: give it or the scene a `key`")]
    PendingWithoutKey { at: String },

    #[error("daw.tones takes a whole number: daw.tones(5)")]
    TonesNotWhole,

    #[error("keyboard.grid: offset is a whole number of degrees or daw.tones(n)")]
    GridOffset,

    #[error("an input's key is a daw.key: daw.scale.dorian:on(daw.note.D4)")]
    InputKey,

    #[error("sequence: unknown field '{field}'")]
    SequenceUnknownField { field: String },

    #[error("sequence: give `steps` or `chain`, not both")]
    SequenceStepsAndChain,

    /// `at` is where the sequence was made; `got` names a type or
    /// `daw.` kind.
    #[error("sequence made at {at}: `chain` is a {got}; it lists patterns")]
    ChainNotAList { at: String, got: String },

    /// `chain` is the pattern's place in the chain, none for `steps`.
    #[error(
        "sequence made at {at}: {} is a {got}; a pattern is a list of steps",
        pattern(*chain)
    )]
    PatternNotAList {
        at: String,
        chain: Option<usize>,
        got: String,
    },

    #[error(
        "sequence made at {at}: {}step {step}: {STEP}; got a table with `{key}`",
        within(*chain)
    )]
    StepKey {
        at: String,
        chain: Option<usize>,
        step: usize,
        key: String,
    },

    #[error(
        "sequence made at {at}: {}step {step}: {STEP}; got a {got}",
        within(*chain)
    )]
    StepNotAStep {
        at: String,
        chain: Option<usize>,
        step: usize,
        got: String,
    },
}

const STEP: &str = "a step is a note, a chord, daw.rest, or a list of these";

fn pattern(chain: Option<usize>) -> String {
    match chain {
        Some(i) => format!("chain[{i}]"),
        None => "`steps`".to_string(),
    }
}

fn within(chain: Option<usize>) -> String {
    match chain {
        Some(i) => format!("chain[{i}] "),
        None => String::new(),
    }
}

impl LuaFault {
    /// Whether the scene line that called stock Lua leads the message.
    /// The sequence's shape faults name where it was made instead.
    pub fn placed(&self) -> bool {
        !matches!(
            self,
            Self::ChainNotAList { .. }
                | Self::SequenceKey { .. }
                | Self::PendingWithoutKey { .. }
                | Self::PatternNotAList { .. }
                | Self::StepKey { .. }
                | Self::StepNotAStep { .. }
        )
    }

    /// `kind` with `data`, as stock Lua passed them to `fail`.
    pub(super) fn read(
        lua: &mlua::Lua,
        kind: &str,
        data: Option<mlua::Table>,
    ) -> mlua::Result<Self> {
        use mlua::LuaSerdeExt;
        let value = match data {
            Some(data) => {
                let tagged = lua.create_table()?;
                tagged.set(kind, data)?;
                mlua::Value::Table(tagged)
            }
            None => mlua::Value::String(lua.create_string(kind)?),
        };
        lua.from_value(value)
    }
}

/// `fail(kind, data)`, bound into each embedded module as its first
/// chunk argument. The fault is placed at the innermost scene line, so a
/// helper's depth never needs counting.
pub(super) fn raise(
    lua: &mlua::Lua,
    (kind, data): (String, Option<mlua::Table>),
) -> mlua::Result<()> {
    let fault = match LuaFault::read(lua, &kind, data) {
        Ok(fault) => fault,
        Err(error) => {
            // stock Lua names a kind or field Rust lacks
            debug_assert!(false, "fail(\"{kind}\"): {error}");
            return Err(error);
        }
    };
    let at = match fault.placed() {
        true => scene_line(lua),
        false => None,
    };
    let kind = super::ErrorKind::Fault {
        fault,
        traceback: Vec::new(),
    };
    Err(mlua::Error::external(
        super::Error::from(kind).made_at(at.as_deref()),
    ))
}

/// `chunk:line` of the innermost frame in a file a scene loaded, by its
/// chunk name, as Lua's own message names it; the load maps it to a path.
fn scene_line(lua: &mlua::Lua) -> Option<String> {
    (0..64).find_map(|level| {
        lua.inspect_stack(level, |debug| {
            let id = debug.source().source?.strip_prefix('@')?.to_string();
            Some(match debug.current_line() {
                Some(line) => format!("{id}:{line}"),
                None => id,
            })
        })
        .flatten()
    })
}

#[cfg(test)]
mod tests;
