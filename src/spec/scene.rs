use super::{Diagnostic, Filter, FilterReport, Freqs, Keymap, MidiInput, Severity, Timeline};

/// A loaded file: a playable timeline plus one report per instrument in it.
pub struct Scene {
    pub timeline: Timeline,
    /// hz for every midi note, baked from Lua so temperament stays there
    pub freqs: Freqs,
    pub(crate) keymap: Keymap,
    /// the scene's `synth.input.midi` inputs, in `input` order
    pub(crate) midi: Vec<MidiInput>,
    /// the one tempo every sequence follows
    pub bpm: f32,
    /// one per sequence in `play`, in order; empty for a scene played by hand
    pub sequences: Vec<Sequence>,
    /// one per instrument, by its label, in the order the notes reach them;
    /// the keyboard plays the first
    pub reports: Vec<(String, Report)>,
    /// runs on the summed output of every voice
    pub filter: Option<Filter>,
    /// what `check` shows about `filter`
    pub filter_report: Option<FilterReport>,
    /// warnings about `freqs`, such as notes tuned above Nyquist
    pub tuning_diagnostics: Vec<Diagnostic>,
    /// what the scene passed to `print` and `synth.log`, in call order
    pub logged: Vec<Diagnostic>,
    /// the home folder's events while loading, for the caller to emit
    pub home: Vec<crate::script::home::Event>,
    /// warnings about the scene as a whole, such as too many instruments
    pub diagnostics: Vec<Diagnostic>,
    /// every table a constructor built, by where it sits in the scene
    pub(crate) structure: Vec<Node>,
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
    /// Every diagnostic, each with what it is about when that is an
    /// instrument, by its label, or the filter.
    pub fn every(&self) -> impl Iterator<Item = (Option<&str>, &Diagnostic)> {
        let reports = self.reports.iter().flat_map(|(name, report)| {
            report
                .diagnostics
                .iter()
                .map(move |d| (Some(name.as_str()), d))
        });
        let filter = self
            .filter_report
            .iter()
            .flat_map(|report| report.diagnostics.iter().map(|d| (Some("filter"), d)));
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
            .filter_report
            .iter()
            .flat_map(|report| &report.diagnostics);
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
