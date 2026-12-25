use super::{Diagnostic, Effect, EffectReport, Freqs, Keymap, MidiInput, Severity, Timeline};

/// A loaded file: a playable timeline plus one report per instrument in it.
pub struct Scene {
    pub timeline: Timeline,
    /// each instrument's `voice_count`, kept for the graph when the player
    /// takes `timeline.instruments`
    pub voices: Vec<usize>,
    /// hz for every midi note, baked from Lua so temperament stays there
    pub freqs: Freqs,
    /// what views call each midi note, baked from the scene's key
    pub names: Names,
    pub(crate) keymap: Keymap,
    /// the scene's `daw.input.midi` inputs, in `input` order
    pub(crate) midi: Vec<MidiInput>,
    /// the one tempo every sequence follows
    pub bpm: f32,
    /// one per sequence in `play`, in order; empty for a scene played by hand
    pub sequences: Vec<Sequence>,
    /// one per instrument, by its label, in the order the notes reach them;
    /// the keyboard plays the first
    pub reports: Vec<(String, Report)>,
    /// run on the summed output of every voice, in order
    pub effects: Vec<Effect>,
    /// what `check` shows about each of `effects`
    pub effect_reports: Vec<EffectReport>,
    /// warnings about `freqs`, such as notes tuned above Nyquist
    pub tuning_diagnostics: Vec<Diagnostic>,
    /// what the scene passed to `print` and `daw.log`, in call order
    pub logged: Vec<Diagnostic>,
    /// warnings about the scene as a whole, such as too many instruments
    pub diagnostics: Vec<Diagnostic>,
    /// the stock files a built-in copy stood in for
    pub fallbacks: Vec<String>,
    /// by instrument index, then `Monitor as usize`
    pub(crate) show: Vec<(usize, [bool; 4])>,
    /// every table a constructor built, by where it sits in the scene
    pub(crate) structure: Vec<Node>,
}

/// A name per MIDI note, as the scene's key spells it: `F♯4`, the same
/// without its octave: `F♯`, and its scale degree: `3`.
#[derive(Clone, Debug, PartialEq)]
pub struct Names {
    names: Vec<String>,
    letters: Vec<String>,
    degrees: Vec<String>,
}

impl Names {
    /// One of each per note from 0.
    pub fn new(names: Vec<String>, letters: Vec<String>, degrees: Vec<String>) -> Self {
        Self {
            names,
            letters,
            degrees,
        }
    }

    /// The scale degree in the scene's key; `None` past the last note.
    pub fn degree(&self, note: u8) -> Option<&str> {
        self.degrees.get(usize::from(note)).map(String::as_str)
    }

    /// `None` past the last note named.
    pub fn name(&self, note: u8) -> Option<&str> {
        self.names.get(usize::from(note)).map(String::as_str)
    }

    /// The name without its octave; `None` past the last note named.
    pub fn letter(&self, note: u8) -> Option<&str> {
        self.letters.get(usize::from(note)).map(String::as_str)
    }
}

/// One sequence of a scene's `play`, as `check` shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Sequence {
    pub(crate) division: f32,
    pub step_ms: f32,
    pub(crate) steps: usize,
    pub(crate) chain: usize,
    pub(crate) loops: usize,
}

/// One table a constructor built, located in the scene. The path is the
/// identity a later reload matches values by, so it never depends on where
/// a table sits in memory.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Node {
    /// where it sits, for example `play[1].steps[1][1].instrument.envelope`;
    /// empty for the root
    pub(crate) path: String,
    /// which constructor built it: `instrument`, `envelope`, ...
    pub(crate) kind: String,
    /// the `file:line` that called the constructor
    pub(crate) at: String,
}

impl Scene {
    /// The first filter among the effects.
    #[cfg(test)]
    pub(crate) fn filter(&self) -> Option<&super::Filter> {
        self.effects.iter().find_map(|effect| match effect {
            Effect::Filter(filter) => Some(filter),
            Effect::Script(_) => None,
        })
    }

    /// What `check` shows about the first filter among the effects.
    #[cfg(test)]
    pub(crate) fn filter_report(&self) -> Option<&super::FilterReport> {
        self.effect_reports.iter().find_map(|report| match report {
            EffectReport::Filter(filter) => Some(filter),
            EffectReport::Script(_) => None,
        })
    }

    /// Every diagnostic, each with what it is about when that is an
    /// instrument or an effect, by its label.
    pub fn every(&self) -> impl Iterator<Item = (Option<&str>, &Diagnostic)> {
        let reports = self.reports.iter().flat_map(|(name, report)| {
            report
                .diagnostics
                .iter()
                .map(move |d| (Some(name.as_str()), d))
        });
        let filter = self.effect_reports.iter().flat_map(|report| {
            report
                .diagnostics()
                .iter()
                .map(move |d| (Some(report.label()), d))
        });
        let scene_wide = self
            .tuning_diagnostics
            .iter()
            .chain(&self.diagnostics)
            .chain(&self.logged)
            .map(|d| (None, d));
        reports.chain(filter).chain(scene_wide)
    }

    /// Nothing raised a diagnostic at `warn` or above, so the scene is safe
    /// to play as written.
    pub fn clean(&self) -> bool {
        let reports = self
            .reports
            .iter()
            .flat_map(|(_, report)| &report.diagnostics);
        let filter = self
            .effect_reports
            .iter()
            .flat_map(EffectReport::diagnostics);
        self.tuning_diagnostics
            .iter()
            .chain(reports)
            .chain(filter)
            .chain(&self.logged)
            .chain(&self.diagnostics)
            .all(|diagnostic| diagnostic.severity() < Severity::Warn)
    }
}

/// Measurements and warnings from a baked instrument. Pure data, so the caller
/// decides whether to log them, print them, or fail on them.
#[derive(Debug)]
pub struct Report {
    /// waves baked into the table; 1 for a plain waveform
    pub(crate) frames: usize,
    pub(crate) peak: f32,
    pub(crate) dc: f32,
    pub(crate) seam: f32,
    pub(crate) clamped: usize,
    pub(crate) attack: usize,
    pub(crate) decay: usize,
    pub(crate) release: usize,
    pub(crate) sustain_level: f32,
    pub diagnostics: Vec<Diagnostic>,
}
