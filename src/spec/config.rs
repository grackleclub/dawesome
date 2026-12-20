use std::path::PathBuf;
use std::time::Duration;

/// Settings for the machine dawesome runs on, from `settings.lua`, as opposed to
/// a scene, which a song carries from one machine to another. Every field is set:
/// the embedded `lua/config/options.lua` supplies whatever a user file omits.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Config {
    pub buffer: BufferConfig,
    /// Events each input's ring holds before the audio thread reads them:
    /// `input.queue`.
    pub queue: usize,
    /// The home folder, where `require` looks after the scene's own
    /// folder: not a setting, but where `settings.lua` was looked for.
    /// `None` when there is no home directory to put the default in.
    pub custom: Option<PathBuf>,
    /// The command `dawesome edit` opens with when `VISUAL` and `EDITOR` are
    /// unset, split on whitespace; empty falls through to the platform's.
    pub editor: Vec<String>,
    /// Time between looks at DAWESOME_HOME's folders while `edit` or `tui`
    /// runs, to keep the editor's index of files current.
    pub index_poll: Duration,
    /// A scene playing more instruments than this gets a warning:
    /// `instrument.count_warn`.
    pub instruments_warn: usize,
    pub input: InputConfig,
    pub watchdog: WatchdogConfig,
    pub tui: TuiConfig,
    pub log: LogConfig,
    pub defaults: DefaultsConfig,
    pub bake: BakeConfig,
}

/// What loading bakes into a scene for the audio thread, which takes it at
/// construction.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct BakeConfig {
    /// points per waveform cycle: `wave.table_size`
    pub table_size: usize,
    /// points per envelope curve and osc slope, plus one: `slope.points`
    pub curve_points: usize,
    /// a stolen voice's velocity ease: `instrument.steal_glide`
    pub steal_glide: Duration,
    /// the filter cutoff's glide to a new value: `filter.cutoff_glide`
    pub cutoff_glide: Duration,
}

/// What a scene's constructors fill in for a field it leaves out: each
/// `*_default` in `settings.lua`, as `scene.bpm_default`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct DefaultsConfig {
    pub bpm: f64,
    pub voice_count: u32,
    pub note_duration: f64,
    pub note_velocity: u8,
    pub sequence_division: f64,
    pub sequence_loop: u32,
    pub lfo_rate: f64,
    pub position_mod_depth: f64,
    pub filter_resonance: f64,
    pub filter_gain: f64,
    pub keyboard: KeyboardDefaults,
}

/// A keyboard's own defaults: `input.keyboard.*_default` in `settings.lua`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct KeyboardDefaults {
    pub velocity: u8,
    /// ms
    pub gate: f64,
    /// ms
    pub autorepeat_threshold: f64,
    /// ms
    pub doubletap_threshold: f64,
    pub octave: i32,
    pub octave_low: u32,
    pub octave_high: u32,
}

/// Inputs: `input.*` in `settings.lua`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct InputConfig {
    pub audio: InputAudioConfig,
}

/// Hardware device input: `input.audio` in `settings.lua`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct InputAudioConfig {
    /// Which device input channel the input.audio meter shows (1-indexed,
    /// 0: loudest).
    pub channel: usize,
}

/// The callback size: `buffer` in `settings.lua`.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct BufferConfig {
    /// Frames per callback to start at, for output and input. `None`
    /// starts at the platform's.
    pub size: Option<u32>,
    /// Never fall back to a larger size, even when failing.
    pub fixed: bool,
    pub max: u32,
    /// What a failing size is multiplied by for the next: `fallback_factor`.
    pub factor: u32,
}

impl BufferConfig {
    /// The size to try after `frames` fails, if not past `max`.
    pub fn next(&self, frames: u32) -> Option<u32> {
        frames
            .checked_mul(self.factor)
            .filter(|&next| next > frames && next <= self.max)
    }

    /// `from`, then each size it steps through, up to `max`.
    pub fn ladder(&self, from: u32) -> Vec<u32> {
        std::iter::successors(Some(from), |&at| self.next(at)).collect()
    }
}

/// Reopening a stream whose callback stops without an error: `watchdog`
/// in `settings.lua`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct WatchdogConfig {
    /// Silence that counts as a stall.
    pub threshold: Duration,
    /// The same, counted in buffers of the last callback's size.
    pub threshold_buffers: u32,
    /// true: a stall at the lesser of the two thresholds; false: the greater.
    pub strict: bool,
    /// The wait between reopen attempts.
    pub retry: Duration,
}

/// Configure `log.jsonl` records and retention.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct LogConfig {
    /// the least severe event recorded
    pub level: super::Severity,
    /// hours of rotated files kept
    pub age_hours: u64,
    /// KiB of log kept, the current file included; the current file
    /// rotates once it alone reaches this
    pub size_kb: u64,
    /// true: prune on any limit being met;
    /// false: prune only on all limits being met.
    pub strict: bool,
}

/// How the terminal view runs and draws.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct TuiConfig {
    /// Time between redraws, and the longest a key read waits.
    pub poll: Duration,
    /// How long a peak marker holds before it falls.
    pub meter_hold: Duration,
    /// How long a fall across the whole meter takes.
    pub meter_fall: Duration,
    /// The quietest level the meter shows, in dB below full scale.
    pub meter_floor_db: f32,
    /// How far back each latency row's readings reach.
    pub latency_window: Duration,
    /// Timing records the callback can push before the view drains them;
    /// the ring is allocated once, when the session opens.
    pub latency_records: usize,
    /// The latency scale's left end, in ms; below `latency_ceil_ms`.
    pub latency_floor_ms: f32,
    /// The latency scale's right end, in ms.
    pub latency_ceil_ms: f32,
    pub input_budget: Budget,
    pub midi_budget: Budget,
    pub render_budget: Budget,
    pub output_budget: Budget,
    pub total_budget: Budget,
    /// Frames per second below which the view's rate turns yellow, then
    /// red; `danger` is below `warn`, since a higher rate is better.
    pub fps: Budget,
    /// Faults each producing thread can push before the view drains them;
    /// each ring is allocated once, when the stream opens.
    pub faults: usize,
    /// The stream the scope reads at start.
    pub source_stream: StreamName,
    /// The channel the scope reads at start, from 1; 0 is the mix of all.
    pub source_channel: usize,
    /// How much of each stream its tee holds for the view to drain.
    pub source_tee: Duration,
    /// How much of its source the scope keeps to find a trigger in.
    pub scope_history: Duration,
    /// Cycles of the sounding pitch the scope's window spans.
    pub scope_cycles: f32,
    /// Samples per spectrum transform, a power of two.
    pub spectrum_size: usize,
    /// The quietest level the spectrum shows, in dB below full scale.
    pub spectrum_floor_db: f32,
    /// Percent of a maximized node the spectrum takes.
    pub spectrum_height: f32,
    /// Events the log pane shows at once.
    pub log_rows: u16,
    /// Events queued for the view before it drains them; allocated once,
    /// when the TUI starts.
    pub log_queue: usize,
    /// Events the log pane keeps to scroll back through.
    pub log_history: usize,
    /// Cells, width and height, below which each monitor shows only its
    /// letter; indexed scope, spectrum, gain, tuner.
    pub monitor_floor: [(u16, u16); 4],
    /// The monitors each kind of node shows at start.
    pub monitor_show: Show,
    /// Time between a tuner's pitch detections; it holds its reading
    /// between them.
    pub monitor_tuner_interval: Duration,
    /// How long a warning or error stays in the footer.
    pub footer_fade: Duration,
    /// How long an alert flashes before it settles.
    pub footer_flash: Duration,
    /// How long an alert stays reversed, then plain, while it flashes.
    pub footer_blink: Duration,
    /// Whether the debug pane shows at start.
    pub debug_visible: bool,
    /// A shortcut key where it shows, in `NORMAL`.
    pub colour_shortcut: ratatui::style::Color,
    /// `NORMAL`: the footer's mode block and the focused node.
    pub colour_normal: ratatui::style::Color,
    /// `INSTRUMENT`: the footer's mode block and the focused node.
    pub colour_instrument: ratatui::style::Color,
    /// A warning in the footer, and its count.
    pub colour_warn: ratatui::style::Color,
    /// An error in the footer, and its count.
    pub colour_error: ratatui::style::Color,
    /// What recedes: a monitor's dots, a node with no tap.
    pub colour_dim: ratatui::style::Color,
}

/// Which monitors a kind of node shows at start, each indexed scope,
/// spectrum, gain, tuner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Show {
    /// an instrument's
    pub voice: [bool; 4],
    /// the audio input heard through the mix
    pub through: [bool; 4],
    /// the output's
    pub out: [bool; 4],
}

/// A stream of frames a view can read, by the name `settings.lua` gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum StreamName {
    /// what the device plays, after the clamp
    OutputAudio,
    /// what hardware device input hears
    InputAudio,
}

impl StreamName {
    pub const ALL: [Self; 2] = [Self::InputAudio, Self::OutputAudio];

    pub fn name(self) -> &'static str {
        match self {
            Self::OutputAudio => "output.audio",
            Self::InputAudio => "input.audio",
        }
    }
}

/// Where a reading turns yellow, then red: ms for a latency stage, where
/// `warn` is below `danger`, or frames per second for the view.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Budget {
    pub warn: f32,
    pub danger: f32,
}
