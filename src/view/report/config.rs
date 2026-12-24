use super::*;

/// The line naming an out-of-date `settings.lua` and what brings it up to date.
pub const OUTDATED: &str = "settings.lua is old; `dawesome edit --sync` adds newer options";

/// Where `settings.lua` is looked for, and the settings in effect, by the
/// names `settings.lua` gives them; times are in ms.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct ConfigReport {
    /// `None` when there is no folder to look in
    pub file: Option<PathBuf>,
    pub file_exists: bool,
    /// 0 leaves it to the platform, as in `settings.lua`
    pub buffer_frames: u32,
    pub queue: usize,
    /// the home folder settings.lua is in
    pub custom: Option<PathBuf>,
    /// empty: the next editor in line
    pub editor: String,
    /// ms between looks at DAWESOME_HOME's folders while edit or tui runs
    pub index_poll: f64,
    pub input: InputReport,
    pub tui: TuiReport,
    pub log: LogReport,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct InputReport {
    pub audio: InputAudioReport,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct InputAudioReport {
    /// 0 is the loudest
    pub channel: usize,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct TuiReport {
    pub poll: f64,
    pub meter_hold: f64,
    pub meter_fall: f64,
    pub meter: MeterReport,
    pub fps: FpsReport,
    pub faults: usize,
}

/// Each frame rate level's floor, a fraction of the ideal rate.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct FpsReport {
    pub good: f32,
    pub ok: f32,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct MeterReport {
    pub floor: f32,
    pub latency: LatencyReport,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct LatencyReport {
    pub window: f64,
    pub records: usize,
    pub floor: f32,
    pub ceil: f32,
    pub input: Limits,
    pub midi: Limits,
    pub render: Limits,
    pub output: Limits,
    pub total: Limits,
}

/// Where a reading turns yellow, then red.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Limits {
    pub warn: f32,
    pub danger: f32,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct LogReport {
    /// the least severe event recorded
    pub level: Severity,
    /// the level clipped output logs at
    pub clip: Severity,
    /// hours of rotated files kept
    pub age_hours: u64,
    /// KiB of log kept
    pub size_kb: u64,
    /// true: a rotated file goes once past either bound; false: both
    pub strict: bool,
}

fn ms(duration: Duration) -> f64 {
    duration.as_nanos() as f64 / 1e6
}

impl ConfigReport {
    pub fn new(path: Option<&Path>, config: &Config) -> Self {
        let limits = |budget: crate::spec::Budget| Limits {
            warn: budget.warn,
            danger: budget.danger,
        };
        let tui = &config.tui;
        Self {
            file: path.map(Path::to_path_buf),
            file_exists: path.is_some_and(Path::exists),
            buffer_frames: config.buffer.size.unwrap_or(0),
            queue: config.queue,
            custom: config.custom.clone(),
            editor: config.editor.join(" "),
            index_poll: ms(config.index_poll),
            input: InputReport {
                audio: InputAudioReport {
                    channel: config.input.audio.channel,
                },
            },
            tui: TuiReport {
                poll: ms(tui.poll),
                meter_hold: ms(tui.meter_hold),
                meter_fall: ms(tui.meter_fall),
                meter: MeterReport {
                    floor: tui.meter_floor_db,
                    latency: LatencyReport {
                        window: ms(tui.latency_window),
                        records: tui.latency_records,
                        floor: tui.latency_floor_ms,
                        ceil: tui.latency_ceil_ms,
                        input: limits(tui.input_budget),
                        midi: limits(tui.midi_budget),
                        render: limits(tui.render_budget),
                        output: limits(tui.output_budget),
                        total: limits(tui.total_budget),
                    },
                },
                fps: FpsReport {
                    good: tui.fps.good,
                    ok: tui.fps.ok,
                },
                faults: tui.faults,
            },
            log: LogReport {
                level: config.log.level,
                clip: config.tui.clip_level,
                age_hours: config.log.age_hours,
                size_kb: config.log.size_kb,
                strict: config.log.strict,
            },
        }
    }
}

impl Pretty for ConfigReport {
    fn pretty(&self, color: bool) -> String {
        let file = match &self.file {
            Some(path) if self.file_exists => path.display().to_string(),
            Some(path) => format!("{} (none; defaults)", path.display()),
            None => "no DAWESOME_HOME, XDG_DATA_HOME, or HOME (defaults)".to_string(),
        };
        let buffer = match self.buffer_frames {
            0 => "platform default".to_string(),
            frames => format!("{frames} frames"),
        };
        let ms = |ms: f64| format!("{ms} ms");
        let budget = |b: &Limits| format!("warn {} ms, red {} ms", b.warn, b.danger);
        let tui = &self.tui;
        let latency = &tui.meter.latency;
        table::pairs(
            "settings",
            &[
                ("file", file),
                ("buffer", buffer),
                ("input queue", format!("{} events", self.queue)),
                (
                    "editor",
                    match self.editor.as_str() {
                        "" => "unset".to_string(),
                        editor => editor.to_string(),
                    },
                ),
                ("index poll", format!("{} ms", self.index_poll)),
                (
                    "input.audio meter",
                    match self.input.audio.channel {
                        0 => "loudest channel".to_string(),
                        n => format!("channel {n}"),
                    },
                ),
                ("tui poll", ms(tui.poll)),
                ("meter hold", ms(tui.meter_hold)),
                ("meter fall", ms(tui.meter_fall)),
                ("meter floor", format!("{} dB", tui.meter.floor)),
                ("latency window", ms(latency.window)),
                ("latency records", latency.records.to_string()),
                (
                    "latency scale",
                    format!("{} to {} ms", latency.floor, latency.ceil),
                ),
                ("latency input", budget(&latency.input)),
                ("latency midi", budget(&latency.midi)),
                ("latency render", budget(&latency.render)),
                ("latency output", budget(&latency.output)),
                ("latency total", budget(&latency.total)),
                (
                    "fps",
                    format!(
                        "good from {}, ok from {} of ideal",
                        tui.fps.good, tui.fps.ok
                    ),
                ),
                ("faults", tui.faults.to_string()),
                ("log level", self.log.level.label().to_string()),
                ("log clip", self.log.clip.label().to_string()),
                (
                    "log pruned",
                    format!(
                        "past {} h {} {} KiB",
                        self.log.age_hours,
                        if self.log.strict { "or" } else { "and" },
                        self.log.size_kb,
                    ),
                ),
            ],
            false,
            color,
        )
    }
}
