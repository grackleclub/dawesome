//! Frame sources: the streams a view can read samples from, and which part
//! of one it reads. A view reads `Sources`, never a tee, so another stream
//! joins as one more entry without the view changing.

use std::collections::VecDeque;
use std::fmt;

use crate::audio::Tee;

/// Which samples of a stream's frames a view reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pick {
    /// the mean of every channel, so a full-scale frame stays at full scale
    Mix,
    /// one channel, from 0
    Channel(usize),
}

/// A stream, by its index in `Sources`, and the samples read from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Selection {
    pub(crate) stream: usize,
    pub(crate) pick: Pick,
}

impl Selection {
    /// The one after this, given each stream's channel count: a stream's
    /// mix, then each of its channels, then the next stream's mix. A mono
    /// stream has only its mix, which is its one channel.
    pub(crate) fn next(self, channels: &[usize]) -> Self {
        let count = channels.get(self.stream).copied().unwrap_or(0);
        let pick = match self.pick {
            Pick::Mix if count > 1 => Some(Pick::Channel(0)),
            Pick::Channel(i) if i + 1 < count => Some(Pick::Channel(i + 1)),
            _ => None,
        };
        match pick {
            Some(pick) => Self { pick, ..self },
            None => Self {
                stream: (self.stream + 1) % channels.len().max(1),
                pick: Pick::Mix,
            },
        }
    }
}

/// One stream of frames, or the place of one the device could not open,
/// which stays listed so a view can say it is missing.
pub(crate) struct Stream {
    pub(crate) name: String,
    pub(crate) sample_rate: f32,
    tee: Option<Tee>,
}

impl Stream {
    pub(crate) fn new(name: impl Into<String>, sample_rate: f32, tee: Tee) -> Self {
        Self {
            name: name.into(),
            sample_rate,
            tee: Some(tee),
        }
    }

    /// A stream that is not open, at the rate of the one it stands beside.
    pub(crate) fn missing(name: impl Into<String>, sample_rate: f32) -> Self {
        Self {
            name: name.into(),
            sample_rate,
            tee: None,
        }
    }

    /// 0 when the stream is not open.
    pub(crate) fn channels(&self) -> usize {
        self.tee.as_ref().map_or(0, |tee| tee.channels)
    }

    /// Drain every whole frame, handing `out` each one's mix and its
    /// `channel`, which is 0.0 when the frame has no such channel.
    fn drain(&mut self, channel: Option<usize>, out: &mut impl FnMut(f32, f32)) {
        let Some(tee) = &mut self.tee else {
            return;
        };
        let channels = tee.channels.max(1);
        let frames = tee.samples.slots() / channels;
        let Ok(chunk) = tee.samples.read_chunk(frames * channels) else {
            return;
        };
        let (head, tail) = chunk.as_slices();
        let mut samples = head.iter().chain(tail).copied();
        for _ in 0..frames {
            let mut sum = 0.0;
            let mut picked = 0.0;
            for (i, sample) in samples.by_ref().take(channels).enumerate() {
                sum += sample;
                if channel == Some(i) {
                    picked = sample;
                }
            }
            out(sum / channels as f32, picked);
        }
        chunk.commit_all();
    }
}

/// Every stream a view can read, the one it reads now, and the newest
/// samples of each, which every view of them reads.
pub(crate) struct Sources {
    streams: Vec<Stream>,
    selection: Selection,
    /// oldest first, at most `keep` long
    recent: VecDeque<f32>,
    /// each stream's mix, oldest first, at most `keep` long
    windows: Vec<VecDeque<f32>>,
    keep: usize,
}

impl Sources {
    /// `streams`, reading `selection`, which must name one of them.
    pub(crate) fn new(streams: Vec<Stream>, selection: Selection) -> Self {
        assert!(selection.stream < streams.len(), "no such stream");
        Self {
            streams,
            selection,
            recent: VecDeque::new(),
            windows: Vec::new(),
            keep: 0,
        }
    }

    /// Hold the newest `samples` of the selection, and of each stream's
    /// mix, from the next `read` on, allocated here, once.
    pub(crate) fn keep(&mut self, samples: usize) {
        self.keep = samples;
        self.recent = VecDeque::with_capacity(samples);
        self.windows = self
            .streams
            .iter()
            .map(|_| VecDeque::with_capacity(samples))
            .collect();
    }

    /// Read `selection` from the next `read` on, forgetting the old one's
    /// samples so no view draws its tail; one naming no stream is ignored.
    pub(crate) fn select(&mut self, selection: Selection) {
        if selection.stream < self.streams.len() && selection != self.selection {
            self.selection = selection;
            self.recent.clear();
        }
    }

    pub(crate) fn sample_rate(&self) -> f32 {
        self.streams[self.selection.stream].sample_rate
    }

    /// Whether the stream called `name` is listed and open.
    pub(crate) fn is_open(&self, name: &str) -> bool {
        self.streams
            .iter()
            .any(|stream| stream.name == name && stream.tee.is_some())
    }

    /// How many streams are listed, open or not.
    pub(crate) fn len(&self) -> usize {
        self.streams.len()
    }

    #[cfg(test)]
    pub(crate) fn name(&self, stream: usize) -> &str {
        &self.streams[stream].name
    }

    pub(crate) fn rate(&self, stream: usize) -> f32 {
        self.streams[stream].sample_rate
    }

    /// Drain every stream, keeping the mix of each frame in its window and
    /// the selection's pick in `recent`. All of it, every time: a full tee
    /// drops its newest frames and counts them as a fault.
    pub(crate) fn read(&mut self) {
        let selection = self.selection;
        let keep = self.keep;
        let recent = &mut self.recent;
        for (i, stream) in self.streams.iter_mut().enumerate() {
            let selected = i == selection.stream;
            let channel = match selection.pick {
                Pick::Channel(c) if selected => Some(c),
                _ => None,
            };
            let mut window = self.windows.get_mut(i);
            stream.drain(channel, &mut |mix, picked| {
                if let Some(window) = window.as_deref_mut() {
                    push(window, keep, mix);
                }
                if selected {
                    let sample = if channel.is_some() { picked } else { mix };
                    push(recent, keep, sample);
                }
            });
        }
    }

    /// The newest mix samples read from `stream`, oldest first.
    pub(crate) fn window(&mut self, stream: usize) -> &[f32] {
        self.windows[stream].make_contiguous()
    }

    /// The newest samples read from the selection, oldest first.
    pub(crate) fn recent(&mut self) -> &[f32] {
        self.recent.make_contiguous()
    }
}

/// Append `sample`, dropping the oldest once `keep` are held.
fn push(window: &mut VecDeque<f32>, keep: usize, sample: f32) {
    if window.len() == keep {
        window.pop_front();
    }
    if keep > 0 {
        window.push_back(sample);
    }
}

impl fmt::Display for Sources {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let stream = &self.streams[self.selection.stream];
        let name = &stream.name;
        if stream.tee.is_none() {
            return write!(f, "{name} (none)");
        }
        match self.selection.pick {
            Pick::Mix => write!(f, "{name} mix"),
            Pick::Channel(i) => write!(f, "{name} ch {}", i + 1),
        }
    }
}

#[cfg(test)]
mod tests;
