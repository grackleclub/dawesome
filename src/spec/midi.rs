/// A MIDI input's device: auto, or one by name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Device {
    /// every port that is not a system pass-through
    Auto,
    /// the device that reports this name
    Named(String),
}

impl Device {
    /// How the status line names it.
    pub(crate) fn label(&self) -> &str {
        match self {
            Self::Auto => "auto",
            Self::Named(name) => name,
        }
    }
}

/// One `daw.input.midi` input, with connections baked to instrument indices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MidiInput {
    pub device: Device,
    /// 1 to 16; `None` takes every channel
    pub channel: Option<u8>,
    /// every instrument it is connected to; each note plays them all
    pub instruments: Vec<usize>,
    /// where its box's piano strip starts: 4 spans C4 to C6
    pub octave: i8,
}
