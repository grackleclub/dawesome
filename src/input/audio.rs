//! `input.audio`: hardware device input, teed as a frame source
//! and metered. Only the same device: it shares the output's clock, so
//! the two cannot drift apart.

use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;

use crate::audio::device::{buffer_size, frames, readable, stream_error, Slot};
use crate::audio::events;
use crate::audio::realtime::{Ask, Promoter};
use crate::audio::render::push;
use crate::audio::{Error, Fault, Faults, Reporter, Stats};
use crate::output;
use crate::spec::{BufferOrigin, StreamName};

/// The input side of the output's device.
pub struct Device {
    pub(crate) config: cpal::SupportedStreamConfig,
    pub(crate) buffer: cpal::BufferSize,
    pub sample_rate: u32,
    pub channels: usize,
}

/// Which samples of each input.audio frame its meter reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    /// the loudest of every channel
    All,
    /// one channel, from 0
    One(usize),
}

/// `device`'s default input, if it has one in a format dawesome reads. Its
/// buffer is the output's when the input takes that size, and the
/// platform's when not, since a scope needs no particular one.
pub(crate) fn negotiate(
    device: &cpal::Device,
    name: &str,
    buffer_frames: Option<u32>,
    source: BufferOrigin,
) -> Option<Device> {
    let config = match device.default_input_config() {
        Ok(config) => config,
        Err(error) => {
            events::no_input(name, &error.to_string());
            return None;
        }
    };
    let format = config.sample_format();
    if !readable(format) || config.channels() == 0 {
        events::unreadable(name, format.into(), config.channels());
        return None;
    }
    let buffer = buffer_size(buffer_frames, config.buffer_size()).unwrap_or_default();
    let sample_rate = config.sample_rate();
    let channels = config.channels() as usize;
    events::negotiated(
        StreamName::InputAudio,
        name,
        sample_rate,
        channels,
        format.into(),
        frames(buffer),
        source,
    );
    Some(Device {
        config,
        buffer,
        sample_rate,
        channels,
    })
}

/// The input.audio stream on `output`'s device, ready for the output
/// thread to start: it pushes every frame to `tee` and the peak of
/// `channel` to `stats`. `None` when the device has no input.
pub(crate) fn prepare(
    output: &output::audio::Device,
    tee: rtrb::Producer<f32>,
    channel: Channel,
    stats: Arc<Stats>,
    faults: &mut Faults,
) -> Option<Input> {
    let input = output.input.as_ref()?;
    Some(Input {
        device: output.device.clone(),
        config: cpal::StreamConfig {
            buffer_size: input.buffer,
            ..input.config.config()
        },
        format: input.config.sample_format(),
        range: *input.config.buffer_size(),
        channels: input.channels,
        sample_rate: input.sample_rate,
        channel,
        stats,
        stream: None,
        promoter: None,
        // one ring each, as for the output
        parts: Slot::new(Parts {
            tee,
            faults: faults.ring(),
            errors: faults.ring(),
        }),
    })
}

/// `frames`, brought within `range`.
fn within(frames: u32, range: &cpal::SupportedBufferSize) -> u32 {
    match *range {
        cpal::SupportedBufferSize::Range { min, max } => frames.clamp(min, max),
        cpal::SupportedBufferSize::Unknown => frames,
    }
}

/// What the input callbacks own.
struct Parts {
    tee: rtrb::Producer<f32>,
    faults: Reporter,
    /// the error callback's
    errors: Reporter,
}

/// The input.audio stream, which the output thread starts, watches, and
/// reopens with the output.
pub struct Input {
    device: cpal::Device,
    config: cpal::StreamConfig,
    format: SampleFormat,
    /// the sizes the device takes
    range: cpal::SupportedBufferSize,
    channels: usize,
    sample_rate: u32,
    channel: Channel,
    stats: Arc<Stats>,
    stream: Option<cpal::Stream>,
    /// shared with the callbacks, as the output's are
    parts: Slot<Parts>,
    /// promotes each new stream's callback thread
    promoter: Option<Promoter>,
}

impl Input {
    /// This input, with each stream's callback thread promoted by
    /// `promoter`.
    pub(crate) fn promoted(self, promoter: Option<Promoter>) -> Self {
        Self { promoter, ..self }
    }

    /// Build and start the stream, with the parts taken back from the last.
    pub(crate) fn start(&mut self) -> Result<(), Error> {
        let parts = self.parts.take().ok_or(Error::Held)?;
        // a new slot, so the old callbacks find theirs empty if they wake
        self.parts = Slot::new(parts);
        let parts = self.parts.clone();
        let stats = Arc::clone(&self.stats);
        let ask = self.promoter.as_ref().map(Promoter::ask);
        let built = match self.format {
            SampleFormat::I16 => build::<i16>(self, parts, stats, ask),
            SampleFormat::I32 => build::<i32>(self, parts, stats, ask),
            _ => build::<f32>(self, parts, stats, ask),
        };
        self.stream = Some(built.map_err(|source| Error::Input { source })?);
        Ok(())
    }

    /// Count `error` from a start that failed, and push it as a fault.
    pub(crate) fn failed(&self, error: &cpal::Error) {
        let mut held = self.parts.0.try_lock();
        match held.as_mut().ok().and_then(|held| held.as_mut()) {
            Some(parts) => stream_error(
                &self.stats,
                &mut parts.errors,
                error,
                StreamName::InputAudio,
            ),
            None => {
                self.stats
                    .errors(StreamName::InputAudio)
                    .fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    pub(crate) fn take(&mut self) -> Option<cpal::Stream> {
        self.stream.take()
    }

    /// Ask for `frames` from the next start on, or the platform's size when
    /// the device takes no such size.
    /// Ask for `frames` from the next start on, within the sizes the
    /// device takes, so a step never leaves the input at the platform's
    /// size while the output moves.
    pub(crate) fn resize(&mut self, frames: u32) {
        self.config.buffer_size = cpal::BufferSize::Fixed(within(frames, &self.range));
    }

    /// The most frames the device takes, when it says.
    pub(crate) fn most(&self) -> Option<u32> {
        match self.range {
            cpal::SupportedBufferSize::Range { max, .. } => Some(max),
            cpal::SupportedBufferSize::Unknown => None,
        }
    }

    /// The frames the stream last asked for; `None` for the platform's.
    pub(crate) fn asked(&self) -> Option<u32> {
        match self.config.buffer_size {
            cpal::BufferSize::Fixed(frames) => Some(frames),
            cpal::BufferSize::Default => None,
        }
    }
}

/// What one input.audio callback took.
#[derive(Debug, Default, PartialEq)]
struct Taken {
    /// largest finite magnitude on the meter's channel
    peak: f32,
    /// frames the input.audio tee had no room for
    dropped: u64,
}

/// Push `data`'s whole frames to `tee` as f32, and find the peak of
/// `channel`. Split out of the callback so it can be tested without a
/// device.
fn take<T>(data: &[T], channels: usize, channel: Channel, tee: &mut rtrb::Producer<f32>) -> Taken
where
    T: Sample,
    f32: FromSample<T>,
{
    let samples = data.iter().map(|&sample| f32::from_sample(sample));
    let peak = samples
        .clone()
        .enumerate()
        .filter(|(i, _)| match channel {
            Channel::All => true,
            Channel::One(one) => i % channels == one,
        })
        .map(|(_, sample)| sample.abs())
        .filter(|sample| sample.is_finite())
        .fold(0.0, f32::max);
    Taken {
        peak,
        dropped: push(tee, samples, channels),
    }
}

/// Count one callback's `taken` into `stats`, and push a fault when its
/// tee was full.
fn account(stats: &Stats, faults: &mut Reporter, taken: &Taken) {
    stats.record_input_audio_peak(taken.peak);
    if taken.dropped > 0 {
        stats
            .input_audio_tee_dropped
            .fetch_add(taken.dropped, Ordering::Relaxed);
        faults.push(Fault::InputAudioTeeDropped {
            frames: taken.dropped,
        });
    }
}

fn build<T>(
    input: &Input,
    parts: Slot<Parts>,
    stats: Arc<Stats>,
    ask: Option<Ask>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample + 'static,
    f32: FromSample<T>,
{
    let channels = input.channels;
    let channel = input.channel;
    let sample_rate = input.sample_rate;
    let error_stats = Arc::clone(&stats);
    let error_parts = parts.clone();
    // each stream runs its callback on a thread of its own
    let mut ask = ask;
    let stream = input.device.build_input_stream(
        input.config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            let start = Instant::now();
            if let Some(ask) = ask.take() {
                ask.current_thread();
            }
            // locked only while the watchdog takes them back
            let Ok(mut held) = parts.0.try_lock() else {
                return;
            };
            let Some(Parts { tee, faults, .. }) = held.as_mut() else {
                return;
            };
            let taken = take(data, channels, channel, tee);
            account(&stats, faults, &taken);
            let frames = (data.len() / channels.max(1)) as u32;
            stats
                .input_frames
                .fetch_add(u64::from(frames), Ordering::Relaxed);
            stats.input_buffer_frames.store(frames, Ordering::Relaxed);
            stats.input_streak.store(0, Ordering::Relaxed);
            let used_us = start.elapsed().as_micros() as u32;
            stats.input_callback_us.store(used_us, Ordering::Relaxed);
            timed(&stats, faults, frames, used_us, sample_rate);
        },
        // as the output's: counted and kept as a kind, never printed
        move |error| {
            let mut held = error_parts.0.try_lock();
            match held.as_mut().ok().and_then(|held| held.as_mut()) {
                Some(parts) => {
                    stream_error(
                        &error_stats,
                        &mut parts.errors,
                        &error,
                        StreamName::InputAudio,
                    );
                }
                // the count is kept even when the record cannot be
                None => {
                    error_stats
                        .errors(StreamName::InputAudio)
                        .fetch_add(1, Ordering::Relaxed);
                }
            }
        },
        None,
    )?;
    stream.play()?;
    Ok(stream)
}

/// Record a callback's load against its `frames`' deadline, and count and
/// push it as an overrun when it ran past.
fn timed(stats: &Stats, faults: &mut Reporter, frames: u32, used_us: u32, sample_rate: u32) {
    let budget_us = frames as f32 / sample_rate.max(1) as f32 * 1e6;
    if budget_us <= 0.0 {
        return;
    }
    stats
        .input_budget_us
        .store(budget_us as u32, Ordering::Relaxed);
    stats.record_input_load(used_us as f32 / budget_us);
    if used_us as f32 > budget_us {
        stats.input_overruns.fetch_add(1, Ordering::Relaxed);
        faults.push(Fault::Overrun {
            stream: StreamName::InputAudio,
            used_us,
            budget_us: budget_us as u32,
        });
    }
}

#[cfg(test)]
mod tests;
