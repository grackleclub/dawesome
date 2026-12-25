//! What the graph's monitors read of each tapped node, once a frame.

use super::*;
use crate::view::pitch;
use crate::view::widgets::tuner::Reading;

/// One tapped node's views, allocated once.
pub(super) struct Tap {
    pub(super) stream: usize,
    /// triggered, oldest first
    pub(super) wave: Vec<f32>,
    pub(super) transform: Transform,
    pub(super) meter: Meter,
    pub(super) clipped: bool,
    pub(super) history: PeakHistory,
    reading: Option<Reading>,
    since: Duration,
    /// spreads the taps' first runs across one interval
    start: Duration,
    missed: bool,
    interval: Duration,
    /// the gain meter's, in dB
    floor_db: f32,
    detect: pitch::Detect,
    scores: Vec<f32>,
}

pub(super) fn taps(topology: &Topology, config: &TuiConfig) -> Vec<Option<Tap>> {
    let interval = config.monitor_tuner_interval;
    let detect = detect(config);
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
                    meter: Meter::new(config.meter_fall),
                    clipped: false,
                    history: PeakHistory::default(),
                    reading: None,
                    since: start,
                    start,
                    missed: false,
                    interval,
                    floor_db: config.meter_floor_db,
                    detect,
                    scores: Vec::new(),
                }
            })
        })
        .collect()
}

/// The tuner's settings as its detection reads them.
pub(super) fn detect(config: &TuiConfig) -> pitch::Detect {
    let (low, high) = config.monitor_tuner_range;
    pitch::Detect {
        low,
        high,
        window: config.monitor_tuner_window.as_secs_f32(),
        clarity: config.monitor_tuner_clarity,
        harmonic: config.monitor_tuner_harmonic,
        floor: 10f32.powf(config.monitor_tuner_floor_db / 10.0),
    }
}

impl Tap {
    /// A miss keeps the last reading; a second in a row clears it.
    fn tune(&mut self, window: &[f32], rate: f32, tuning: &[f32], dt: Duration) {
        if !self.interval.is_zero() {
            self.since += dt;
            if self.since < self.interval {
                return;
            }
            self.since = Duration::ZERO;
        }
        match pitch::detect(window, rate, self.detect, &mut self.scores) {
            Some(hz) => {
                self.missed = false;
                self.reading = pitch::nearest(hz, tuning);
            }
            None if self.missed => self.reading = None,
            None => self.missed = true,
        }
    }

    pub(super) fn reading(&self) -> Option<Reading> {
        self.reading
    }

    /// The peak and its history always read, so its ballistics stay current; the rest only
    /// while shown.
    pub(super) fn update(
        &mut self,
        shown: [bool; Monitor::COUNT],
        window: &[f32],
        rate: f32,
        scope: &Scope,
        // Hz by MIDI note, the scene's tuning from its root
        tuning: &[f32],
        dt: Duration,
    ) -> anyhow::Result<()> {
        if shown[Monitor::Oscilloscope as usize] {
            self.wave.clear();
            // an instrument's tee is raw: non-finite reads as silence
            let wave = scope.window(window, rate).iter().copied().map(finite);
            self.wave.extend(wave);
        }
        if shown[Monitor::Spectrum as usize] {
            self.transform
                .update(window)
                .context("transforming a tap's spectrum")?;
        }
        if shown[Monitor::Tuner as usize] {
            self.tune(window, rate, tuning, dt);
        } else {
            self.reading = None;
            self.since = self.start;
            self.missed = false;
        }
        // near enough
        let fresh = (rate * dt.as_secs_f32()).ceil() as usize;
        let peak = peak(&window[window.len().saturating_sub(fresh)..]);
        self.meter.update(meter::scale(peak, self.floor_db), dt);
        self.clipped = peak >= 1.0;
        self.history
            .push(meter::scale(peak, self.floor_db), self.clipped);
        Ok(())
    }
}
