//! Frame sources: the streams a view can read samples from. A view reads
//! `Sources`, never a tee, so another stream joins as one more entry
//! without the view changing.

use std::collections::VecDeque;

use crate::audio::Tee;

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

    /// Drain every whole frame, handing `out` each one's mix.
    fn drain(&mut self, out: &mut impl FnMut(f32)) {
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
            let sum: f32 = samples.by_ref().take(channels).sum();
            out(sum / channels as f32);
        }
        chunk.commit_all();
    }
}

/// Every stream a view can read, and the newest samples of each.
pub(crate) struct Sources {
    streams: Vec<Stream>,
    /// each stream's mix, oldest first, at most `keep` long
    windows: Vec<VecDeque<f32>>,
    keep: usize,
}

impl Sources {
    pub(crate) fn new(streams: Vec<Stream>) -> Self {
        Self {
            streams,
            windows: Vec::new(),
            keep: 0,
        }
    }

    /// Hold the newest `samples` of each stream's mix from the next `read`
    /// on, allocated here, once.
    pub(crate) fn keep(&mut self, samples: usize) {
        self.keep = samples;
        self.windows = self
            .streams
            .iter()
            .map(|_| VecDeque::with_capacity(samples))
            .collect();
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

    /// Drain every stream, keeping the mix of each frame in its window.
    /// All of it, every time: a full tee drops its newest frames and
    /// counts them as a fault.
    pub(crate) fn read(&mut self) {
        let keep = self.keep;
        for (i, stream) in self.streams.iter_mut().enumerate() {
            let mut window = self.windows.get_mut(i);
            stream.drain(&mut |mix| {
                if let Some(window) = window.as_deref_mut() {
                    push(window, keep, mix);
                }
            });
        }
    }

    /// The newest mix samples read from `stream`, oldest first.
    pub(crate) fn window(&mut self, stream: usize) -> &[f32] {
        self.windows[stream].make_contiguous()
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

#[cfg(test)]
mod tests;
