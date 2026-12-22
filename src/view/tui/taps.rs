//! What the tree's tiny monitors read of each tapped node, updated once a
//! frame from that node's stream.

use core::fmt::Write;

use super::*;
use crate::view::pitch;

/// One tapped node's views, allocated once when the view starts.
pub(super) struct Tap {
    /// the node's index into `Sources`
    pub(super) stream: usize,
    /// the scope's window, triggered, oldest first
    pub(super) wave: Vec<f32>,
    pub(super) transform: Transform,
    pub(super) meter: Meter,
    /// whether the newest samples reached full scale
    pub(super) clipped: bool,
    /// the tuner's reading, its note then its Hz two spaces apart, as it
    /// draws; empty when there is no pitch or it is hidden; kept to reuse
    /// its allocation
    reading: String,
    /// time since the tuner last ran; at `interval` it runs again
    since: Duration,
    /// what `since` starts from, so the taps' first runs spread across one
    /// interval rather than land on one frame
    start: Duration,
    /// whether the last run found no pitch
    missed: bool,
    /// the tuner's time between runs
    interval: Duration,
    /// scratch for `pitch::detect`
    scores: Vec<f32>,
}

/// One entry per node of `topology`, `Some` for each tapped one.
pub(super) fn taps(topology: &Topology, config: &TuiConfig) -> Vec<Option<Tap>> {
    let interval = config.monitor_tuner_interval;
    let count = topology.nodes.iter().filter(|n| n.stream.is_some()).count();
    let mut tapped = 0u32;
    let plan = Plan::new(config.spectrum_size);
    topology
        .nodes
        .iter()
        .map(|node| {
            node.stream.map(|stream| {
                let start = interval - interval * tapped / count as u32;
                tapped += 1;
                Tap {
                    stream,
                    wave: Vec::new(),
                    transform: Transform::new(&plan),
                    meter: Meter::new(config.meter_hold, config.meter_fall),
                    clipped: false,
                    reading: String::new(),
                    since: start,
                    start,
                    missed: false,
                    interval,
                    scores: Vec::new(),
                }
            })
        })
        .collect()
}

impl Tap {
    /// Run the tuner when its interval is up.
    /// A run that finds no pitch keeps the last reading; a second in a row
    /// clears it, so `—` shows once nothing has read for a full interval
    /// beyond the one that held it.
    fn tune(&mut self, window: &[f32], rate: f32, dt: Duration) {
        self.since += dt;
        if self.since < self.interval {
            return;
        }
        self.since = Duration::ZERO;
        match pitch::detect(window, rate, &mut self.scores) {
            Some(hz) => {
                self.missed = false;
                self.reading.clear();
                // writing to a String cannot fail
                let _ = write!(self.reading, "{}  {hz:.1}", pitch::name(hz));
            }
            None if self.missed => self.reading.clear(),
            None => self.missed = true,
        }
    }

    /// What the tuner reads, `None` without a pitch.
    pub(super) fn reading(&self) -> Option<&str> {
        (!self.reading.is_empty()).then_some(self.reading.as_str())
    }

    /// Read `window`, the stream's newest samples at `rate`, for the
    /// monitors `shown`.
    /// The scope is read as `scope` triggers it, a transform only while
    /// the spectrum shows, and the pitch only while the tuner does.
    /// The gain is always read, so its ballistics stay current.
    /// `dt` is the time since the last frame.
    pub(super) fn update(
        &mut self,
        shown: [bool; 4],
        window: &[f32],
        rate: f32,
        scope: &Scope,
        dt: Duration,
        floor_db: f32,
    ) -> anyhow::Result<()> {
        if shown[Monitor::Oscilloscope as usize] {
            self.wave.clear();
            // an instrument's tee is raw: non-finite reads as silence
            let wave = scope.window(window, rate).iter().copied().map(finite);
            self.wave.extend(wave);
        }
        if shown[Monitor::Spectrograph as usize] {
            self.transform
                .update(window)
                .context("transforming a tap's spectrum")?;
        }
        if shown[Monitor::Tuner as usize] {
            self.tune(window, rate, dt);
        } else {
            self.reading.clear();
            self.since = self.start;
            self.missed = false;
        }
        // the samples that arrived since the last frame, near enough
        let fresh = (rate * dt.as_secs_f32()).ceil() as usize;
        let peak = peak(&window[window.len().saturating_sub(fresh)..]);
        self.meter.update(meter::scale(peak, floor_db), dt);
        self.clipped = peak >= 1.0;
        Ok(())
    }
}
