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
    /// the note each pressed key plays, by its own; `None` plays nothing
    pub notes: MidiNotes,
    /// the tonic of the input's key; none: the scene's
    pub root: Option<u8>,
}

/// What each of MIDI's 128 keys plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MidiNotes(pub [Option<u8>; 128]);

impl MidiNotes {
    /// Every key its own note.
    pub(crate) fn pressed() -> Self {
        Self(std::array::from_fn(|key| u8::try_from(key).ok()))
    }

    pub(crate) fn note(&self, key: u8) -> Option<u8> {
        self.0.get(usize::from(key)).copied().flatten()
    }
}
