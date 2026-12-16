//! `input.audio`: hardware device input, teed as a frame source
//! and metered. Only the same device: it shares the output's clock, so
//! the two cannot drift apart.

use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;
use tracing::{debug, info};

use crate::audio::device::{buffer_size, readable, stream_error};
use crate::audio::render::push;
use crate::audio::{Fault, Faults, Reporter, Stats};
use crate::output;
use crate::spec::StreamName;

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

/// `device`'s default input, if it has one in a format synth reads. Its
/// buffer is the output's when the input takes that size, and the
/// platform's when not, since a scope needs no particular one.
pub(crate) fn negotiate(device: &cpal::Device, buffer_frames: Option<u32>) -> Option<Device> {
    let config = match device.default_input_config() {
        Ok(config) => config,
        Err(error) => {
            debug!(%error, "no input.audio");
            return None;
        }
    };
    let format = config.sample_format();
    if !readable(format) || config.channels() == 0 {
        debug!(?format, channels = config.channels(), "input.audio unread");
        return None;
    }
    let buffer = buffer_size(buffer_frames, config.buffer_size()).unwrap_or_default();
    let sample_rate = config.sample_rate();
    let channels = config.channels() as usize;
    info!(sample_rate, channels, ?format, ?buffer, "input.audio");
    Some(Device {
        config,
        buffer,
        sample_rate,
        channels,
    })
}

/// Build and start the input.audio stream on `output`'s device, pushing
/// every frame to `tee` and the peak of `channel` to `stats`. `None` when
/// the device has no input, or when its stream cannot start, which is
/// counted and pushed as a fault: the output plays on either way.
pub fn stream(
    output: &output::audio::Device,
    tee: rtrb::Producer<f32>,
    channel: Channel,
    stats: Arc<Stats>,
    faults: &mut Faults,
) -> Option<cpal::Stream> {
    let input = output.input.as_ref()?;
    // one ring each, as for the output
    let rings = (faults.ring(), faults.ring());
    let device = &output.device;
    let shared = Arc::clone(&stats);
    let built = match input.config.sample_format() {
        SampleFormat::I16 => build::<i16>(device, input, tee, channel, shared, rings),
        SampleFormat::I32 => build::<i32>(device, input, tee, channel, shared, rings),
        _ => build::<f32>(device, input, tee, channel, shared, rings),
    };
    match built {
        Ok(stream) => Some(stream),
        Err(error) => {
            debug!(%error, "input.audio stream");
            stream_error(&stats, &mut faults.ring(), &error, StreamName::InputAudio);
            None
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
    device: &cpal::Device,
    input: &Device,
    mut tee: rtrb::Producer<f32>,
    channel: Channel,
    stats: Arc<Stats>,
    (mut faults, mut error_faults): (Reporter, Reporter),
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample + 'static,
    f32: FromSample<T>,
{
    let channels = input.channels;
    let error_stats = Arc::clone(&stats);
    let config = cpal::StreamConfig {
        buffer_size: input.buffer,
        ..input.config.config()
    };
    let stream = device.build_input_stream(
        config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            let start = Instant::now();
            let taken = take(data, channels, channel, &mut tee);
            account(&stats, &mut faults, &taken);
            let frames = (data.len() / channels.max(1)) as u32;
            stats.input_buffer_frames.store(frames, Ordering::Relaxed);
            let used_us = start.elapsed().as_micros() as u32;
            stats.input_callback_us.store(used_us, Ordering::Relaxed);
            stats.input_streak.store(0, Ordering::Relaxed);
        },
        // as the output's: counted and kept as a kind, never printed
        move |error| {
            stream_error(
                &error_stats,
                &mut error_faults,
                &error,
                StreamName::InputAudio,
            )
        },
        None,
    )?;
    stream.play()?;
    Ok(stream)
}

#[cfg(test)]
mod tests;
