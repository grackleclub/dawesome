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
    /// A voice's or the output's mute fade: `buffer.mute_fade`.
    pub mute_fade: Duration,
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
    pub linux: LinuxConfig,
    pub tui: TuiConfig,
    pub log: LogConfig,
    pub defaults: DefaultsConfig,
    pub bake: BakeConfig,
    /// Every option's path and its value, in the order `settings.lua`
    /// lists them.
    pub settings: Vec<(String, Setting)>,
}

/// One option's value, as the options list types it. A constant, or a list
/// of them, is its Lua source, as `settings.lua` writes it.
#[derive(Clone, Debug, PartialEq)]
pub enum Setting {
    Integer(i64),
    Number(f64),
    Boolean(bool),
    Text(String),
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
    pub origin: BufferOrigin,
}

/// Where a buffer size was given; `Settings` also when none was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BufferOrigin {
    Flag,
    Env,
    Settings,
}

impl BufferOrigin {
    /// The log field's value.
    pub fn name(self) -> &'static str {
        match self {
            Self::Flag => "flag",
            Self::Env => "env",
            Self::Settings => "settings.lua",
        }
    }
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

/// Settings that only take effect on Linux: `linux` in `settings.lua`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct LinuxConfig {
    pub realtime: RealtimeConfig,
}

/// Realtime scheduling for the output.audio and input.audio callback
/// threads: `linux.realtime`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct RealtimeConfig {
    /// 1 to 99; 0 leaves the thread at normal priority.
    pub priority: u32,
    /// CPU a realtime thread may use without sleeping before the kernel
    /// stops the process.
    pub cpu_limit: Duration,
    /// clean time at normal priority before a demoted callback is promoted
    /// again; doubles after each demotion
    pub recover: Duration,
    /// demotions in one run before the callback stays at normal priority
    pub demotions_max: u32,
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
    /// the window each audio stream's periodic event covers
    pub stream: Duration,
}

/// How the terminal view runs and draws.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct TuiConfig {
    /// Time between redraws, and the longest a key read waits.
    pub poll: Duration,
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
    /// Where the view's frame rate turns from good to ok to bad.
    pub fps: Fps,
    /// The level clipped output logs at, from `log.clip`.
    pub clip_level: super::Severity,
    /// Faults each producing thread can push before the view drains them;
    /// each ring is allocated once, when the stream opens.
    pub faults: usize,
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
    /// Percent of a zoomed node the spectrum takes.
    pub spectrum_height: f32,
    /// Events the log pane shows at once.
    pub log_rows: u16,
    /// The most held notes a MIDI input's box lists.
    pub midi_notes: usize,
    /// Whether held notes show their scale degree rather than their name.
    pub notes_degrees: bool,
    /// Events queued for the view before it drains them; allocated once,
    /// when the TUI starts.
    pub log_queue: usize,
    /// Events the log pane keeps to scroll back through.
    pub log_history: usize,
    /// Whether a long event wraps onto more log rows rather than ending
    /// in `…`.
    pub log_wrap: bool,
    /// The monitors each kind of node shows at start.
    pub monitor_show: Show,
    /// Time between a tuner's detections; it holds its reading between.
    pub monitor_tuner_interval: Duration,
    /// The tuner's lowest and highest pitch, in Hz.
    pub monitor_tuner_range: (f32, f32),
    pub monitor_tuner_tolerances: Tolerances,
    pub monitor_tuner_scale: Scale,
    /// Cells the in-tune band behind the note's name stops short of either
    /// end.
    pub monitor_tuner_pill_inset: u16,
    /// Sound each detection reads, unless the lowest pitch needs more.
    pub monitor_tuner_window: Duration,
    /// Correlation, 0 to 1, a period needs to read as a pitch.
    pub monitor_tuner_clarity: f32,
    /// A shorter period scoring within this share of the best wins.
    pub monitor_tuner_harmonic: f32,
    /// dBFS below which a tuner reads silence.
    pub monitor_tuner_floor_db: f32,
    /// dBFS above which a peak bar draws in `monitor.peak.warn`.
    pub monitor_peak_warn_db: f32,
    /// How long a warning or error stays in the footer.
    pub footer_fade: Duration,
    /// How long an alert flashes before it settles.
    pub footer_flash: Duration,
    /// How long an alert stays reversed, then plain, while it flashes.
    pub footer_blink: Duration,
    /// Whether the diagnostics pane shows at start.
    pub diagnostics_visible: bool,
    /// Entering `INSTRUMENT` on a muted voice unmutes it.
    pub unmute_auto: bool,
    /// Without `unmute_auto`, entering `INSTRUMENT` on a muted voice warns.
    pub unmute_warn: bool,
    /// Every color the TUI draws: each role from `tui.color`, else the theme
    /// `tui.theme` picks, else the default theme.
    pub colors: Colors,
}

/// The TUI's colors, each named for its role's path in a theme, as
/// `peak_clip` for `monitor.peak.clip`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Colors {
    /// the whole frame's fill; `None` keeps the terminal's
    pub background: Option<ratatui::style::Color>,
    /// `NAVIGATE`'s tab and focus; the scene title and menu in every mode
    pub navigate: ratatui::style::Color,
    /// `INSTRUMENT`'s tab and focus
    pub instrument: ratatui::style::Color,
    /// a shortcut key where it shows, in `NAVIGATE`
    pub shortcut: ratatui::style::Color,
    pub peak_active: ratatui::style::Color,
    pub peak_warn: ratatui::style::Color,
    pub peak_clip: ratatui::style::Color,
    pub peak_muted: ratatui::style::Color,
    /// a live tap below the meter floor
    pub peak_floor: ratatui::style::Color,
    pub scope_active: ratatui::style::Color,
    pub scope_muted: ratatui::style::Color,
    /// the scope's zero line
    pub scope_grid: ratatui::style::Color,
    /// the trace of a live tap below the meter floor
    pub scope_floor: ratatui::style::Color,
    pub spectrum_active: ratatui::style::Color,
    pub spectrum_muted: ratatui::style::Color,
    /// the mark of a column below the spectrum floor
    pub spectrum_floor: ratatui::style::Color,
    /// the needle and note within `monitor.tuner.exact`
    pub tuner_exact: ratatui::style::Color,
    pub tuner_near: ratatui::style::Color,
    pub tuner_off: ratatui::style::Color,
    /// the needle past `monitor.tuner.off`, and the reading of no pitch
    pub tuner_none: ratatui::style::Color,
    /// the meter's ticks and center
    pub tuner_grid: ratatui::style::Color,
    /// a node with no tap, a row number with no key
    pub graph_inactive: ratatui::style::Color,
    /// an unmuted edge and its arrow
    pub graph_live: ratatui::style::Color,
    /// the frame rate below `Fps::good`, at or above `Fps::ok`
    pub fps_ok: ratatui::style::Color,
    /// the frame rate below `Fps::ok`
    pub fps_bad: ratatui::style::Color,
    pub meter_ok: ratatui::style::Color,
    pub meter_warn: ratatui::style::Color,
    pub meter_danger: ratatui::style::Color,
    /// a meter's empty track and labels
    pub meter_inactive: ratatui::style::Color,
    /// a latency bar's max mark
    pub meter_max: ratatui::style::Color,
    pub log_error: ratatui::style::Color,
    pub log_warn: ratatui::style::Color,
    pub log_info: ratatui::style::Color,
    pub log_debug: ratatui::style::Color,
    pub log_trace: ratatui::style::Color,
    /// a log row's time and keys
    pub log_inactive: ratatui::style::Color,
    /// help and the quit prompt's frame
    pub popup_border: ratatui::style::Color,
    /// their fill
    pub popup_background: ratatui::style::Color,
    /// every key name in them
    pub popup_key: ratatui::style::Color,
    /// what the keys do, headings, and the words
    pub popup_text: ratatui::style::Color,
    /// what a popup covers, grayed out
    pub popup_under: ratatui::style::Color,
    /// a white key of a MIDI box's strip
    pub key_white: ratatui::style::Color,
    /// a black key
    pub key_black: ratatui::style::Color,
    /// behind the keys
    pub key_background: ratatui::style::Color,
    /// a held key inside the strip
    pub key_pressed: ratatui::style::Color,
    /// a held note above the strip, folded in
    pub key_above: ratatui::style::Color,
    /// a held note below the strip, folded in
    pub key_below: ratatui::style::Color,
}

/// The views a tap has, so a node's shown flags have one each.
pub const MONITORS: usize = 5;

/// Which monitors a kind of node shows at start, by `Monitor as usize`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Show {
    pub voice: [bool; MONITORS],
    /// `input.audio`
    pub input: [bool; MONITORS],
    pub out: [bool; MONITORS],
}

/// Cents either side of a note within which a tuner's reading is exact,
/// near, or off; past `off` it is noise. Each below the next.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Tolerances {
    pub exact: f32,
    pub near: f32,
    pub off: f32,
}

/// The tuner meter's scale, in cents either side of the center: a short
/// tick per cent to `fine`, long ticks every `tick`, ends at `span`, each
/// below the next; at most `zoom` cells a cent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Scale {
    pub span: u16,
    pub tick: u16,
    pub fine: u16,
    pub zoom: u16,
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
    pub fn name(self) -> &'static str {
        match self {
            Self::OutputAudio => "output.audio",
            Self::InputAudio => "input.audio",
        }
    }
}

/// The least frame rate each level holds, as a fraction of the ideal
/// rate `poll` allows; `ok` is below `good`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Fps {
    pub good: f32,
    pub ok: f32,
}

/// Where a latency stage's reading, in ms, turns yellow, then red.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Budget {
    pub warn: f32,
    pub danger: f32,
}
