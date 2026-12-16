//! `output.audio`: the default output device and the stream the player
//! renders into.

use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;
use tracing::info;

use crate::audio::device::{buffer_size, default_device, readable, stream_error};
use crate::audio::render::{fill, Tally};
use crate::audio::{Error, Fault, Faults, Player, Recorder, Reopen, Reporter, Stats};
use crate::input;

/// A negotiated output device, ready to build a stream on.
pub struct Device {
    pub(crate) device: cpal::Device,
    pub(crate) config: cpal::SupportedStreamConfig,
    pub(crate) buffer: cpal::BufferSize,
    pub sample_rate: u32,
    pub channels: usize,
    /// the same device's input, when it has one synth can read
    pub input: Option<input::audio::Device>,
}

impl Device {
    /// The frames per callback asked for; `None` left it to the platform.
    pub fn requested(&self) -> Option<u32> {
        match self.buffer {
            cpal::BufferSize::Fixed(frames) => Some(frames),
            cpal::BufferSize::Default => None,
        }
    }
}

/// Open the default output device, asking for `buffer_frames` per callback
/// if given. Separated from playback so every view and command negotiates
/// the device the same way.
pub fn open(buffer_frames: Option<u32>) -> Result<Device, Error> {
    let device = default_device()?;
    let config = device
        .default_output_config()
        .map_err(|source| Error::Config { source })?;
    let format = config.sample_format();
    if !readable(format) {
        return Err(Error::Format { format });
    }
    if usize::from(config.channels()) > SCRATCH {
        return Err(Error::Channels {
            channels: config.channels(),
            max: SCRATCH,
        });
    }

    let buffer = buffer_size(buffer_frames, config.buffer_size())?;

    let sample_rate = config.sample_rate();
    let channels = config.channels() as usize;
    info!(sample_rate, channels, format = ?config.sample_format(), ?buffer, "device");
    let input = input::audio::negotiate(&device, buffer_frames);

    Ok(Device {
        device,
        config,
        buffer,
        sample_rate,
        channels,
        input,
    })
}

/// Build and start a stream that drives `player`, reporting into `stats`
/// and `faults`, and into `recorder` when one is given.
pub fn stream(
    output: &Device,
    player: Player,
    stats: Arc<Stats>,
    recorder: Option<Recorder>,
    faults: &mut Faults,
) -> Result<Output, Error> {
    // cpal may call the error handler on a thread other than the
    // callback's, so each gets its own ring
    let parts = Parts {
        player,
        recorder,
        faults: faults.ring(),
    };
    let mut output = Output {
        settings: Settings::from(output),
        stream: None,
        stats,
        back: returned(parts),
        errors_back: returned(faults.ring()),
    };
    output.start()?;
    Ok(output)
}

/// A playing output.audio stream, which can be dropped and opened again
/// with the same settings and the same player.
pub struct Output {
    settings: Settings,
    stream: Option<cpal::Stream>,
    stats: Arc<Stats>,
    /// where the callback's parts come back once its stream drops
    back: rtrb::Consumer<Parts>,
    errors_back: rtrb::Consumer<Reporter>,
}

impl Output {
    fn start(&mut self) -> Result<(), Error> {
        // checked together, so neither part is taken without the other
        if self.back.slots() == 0 || self.errors_back.slots() == 0 {
            return Err(Error::Held);
        }
        let (Ok(parts), Ok(errors)) = (self.back.pop(), self.errors_back.pop()) else {
            return Err(Error::Held);
        };
        // a build that fails drops its callbacks, which hands these back
        let (parts, back) = Lease::new(parts);
        let (errors, errors_back) = Lease::new(errors);
        self.back = back;
        self.errors_back = errors_back;
        let stats = Arc::clone(&self.stats);
        let settings = &self.settings;
        self.stream = Some(match settings.format {
            SampleFormat::I16 => build::<i16>(settings, parts, errors, stats, convert),
            SampleFormat::I32 => build::<i32>(settings, parts, errors, stats, convert),
            _ => build::<f32>(settings, parts, errors, stats, direct),
        }?);
        Ok(())
    }
}

impl Reopen for Output {
    type Stream = cpal::Stream;

    fn take(&mut self) -> Option<cpal::Stream> {
        self.stream.take()
    }

    // the parts come back once the taken stream finishes dropping; until
    // then this is `Error::Held`, and the watchdog retries
    fn open(&mut self) -> Result<(), Error> {
        self.start()
    }

    fn device(&self) -> &str {
        &self.settings.name
    }
}

/// What `build` needs of a [`Device`], kept to build again.
struct Settings {
    device: cpal::Device,
    name: String,
    config: cpal::StreamConfig,
    format: SampleFormat,
    channels: usize,
    sample_rate: u32,
    buffer: cpal::BufferSize,
}

impl From<&Device> for Settings {
    fn from(output: &Device) -> Self {
        Self {
            device: output.device.clone(),
            name: output
                .device
                .description()
                .map(|description| description.name().to_string())
                .unwrap_or_default(),
            config: cpal::StreamConfig {
                buffer_size: output.buffer,
                ..output.config.config()
            },
            format: output.config.sample_format(),
            channels: output.channels,
            sample_rate: output.sample_rate,
            buffer: output.buffer,
        }
    }
}

/// What the callback owns.
struct Parts {
    player: Player,
    recorder: Option<Recorder>,
    faults: Reporter,
}

/// Hands its value back through a ring when dropped, so what a callback
/// owns outlives its stream. The ring is allocated beforehand, so a drop
/// on the audio thread does not allocate.
struct Lease<T>(Option<T>, rtrb::Producer<T>);

impl<T> Lease<T> {
    fn new(value: T) -> (Self, rtrb::Consumer<T>) {
        let (home, back) = rtrb::RingBuffer::new(1);
        (Self(Some(value), home), back)
    }
}

impl<T> Drop for Lease<T> {
    fn drop(&mut self) {
        if let Some(value) = self.0.take() {
            let _ = self.1.push(value);
        }
    }
}

/// A ring holding `value`, as a dropped lease leaves it.
fn returned<T>(value: T) -> rtrb::Consumer<T> {
    let (mut home, back) = rtrb::RingBuffer::new(1);
    let _ = home.push(value);
    back
}

/// Told how many events each render pass applied, by live ring.
type Applied<'a> = dyn FnMut(&[u32]) + 'a;

/// Hands `applied` the player's counts, then clears them for the next pass.
fn report(player: &mut Player, applied: &mut Applied) {
    let counts = player.applied();
    applied(counts);
    counts.fill(0);
}

/// Renders straight into an f32 device buffer in one pass.
fn direct(out: &mut [f32], channels: usize, player: &mut Player, applied: &mut Applied) -> Tally {
    let tally = fill(out, channels, player);
    report(player, applied);
    tally
}

/// Samples rendered per pass when the device is not f32: enough to keep
/// the passes few, small enough to live on the callback's stack.
const SCRATCH: usize = 1024;

/// Renders into a stack buffer and converts each sample to `T`, in passes
/// of whole frames so `fill` never sees a frame split across two of them.
fn convert<T>(out: &mut [T], channels: usize, player: &mut Player, applied: &mut Applied) -> Tally
where
    T: Sample + FromSample<f32>,
{
    let mut scratch = [0.0f32; SCRATCH];
    let pass = SCRATCH / channels * channels;
    let mut tally = Tally::default();
    for chunk in out.chunks_mut(pass) {
        let rendered = &mut scratch[..chunk.len()];
        let part = fill(rendered, channels, player);
        report(player, applied);
        for (sample, &value) in chunk.iter_mut().zip(rendered.iter()) {
            *sample = T::from_sample(value);
        }
        tally.frames += part.frames;
        tally.clipped += part.clipped;
        tally.non_finite += part.non_finite;
        tally.peak = tally.peak.max(part.peak);
        tally.output_tee_dropped += part.output_tee_dropped;
    }
    tally
}

/// Count one callback's `tally` into `stats`, given the `used_us` it took,
/// and push a fault for each thing that went wrong.
fn account(stats: &Stats, faults: &mut Reporter, tally: &Tally, used_us: u32, sample_rate: u32) {
    // accumulated in `fill`, then written once per callback rather than
    // once per sample
    stats
        .frames
        .fetch_add(tally.frames as u64, Ordering::Relaxed);
    stats.clipped.fetch_add(tally.clipped, Ordering::Relaxed);
    stats
        .non_finite
        .fetch_add(tally.non_finite, Ordering::Relaxed);
    stats.record_peak(tally.peak);
    stats
        .output_tee_dropped
        .fetch_add(tally.output_tee_dropped, Ordering::Relaxed);
    if tally.output_tee_dropped > 0 {
        faults.push(Fault::OutputAudioTeeDropped {
            frames: tally.output_tee_dropped,
        });
    }

    stats.callback_us_max.fetch_max(used_us, Ordering::Relaxed);
    stats.buffer_frames.store(tally.frames, Ordering::Relaxed);

    // the deadline comes from this callback's own frame count. the driver
    // may vary the buffer, so a ratio of two independent maxima would
    // describe no callback that ever ran.
    let budget_us = tally.frames as f32 / sample_rate as f32 * 1e6;
    if budget_us > 0.0 {
        stats.budget_us.store(budget_us as u32, Ordering::Relaxed);
        stats.record_load(used_us as f32 / budget_us);
        if used_us as f32 > budget_us {
            stats.overruns.fetch_add(1, Ordering::Relaxed);
            faults.push(Fault::Overrun {
                used_us,
                budget_us: budget_us as u32,
            });
        }
    }
}

fn build<T>(
    settings: &Settings,
    mut parts: Lease<Parts>,
    mut errors: Lease<Reporter>,
    stats: Arc<Stats>,
    render: fn(&mut [T], usize, &mut Player, &mut Applied) -> Tally,
) -> Result<cpal::Stream, Error>
where
    T: SizedSample + 'static,
{
    let channels = settings.channels;
    let sample_rate = settings.sample_rate;
    let error_stats = Arc::clone(&stats);
    let stream = settings
        .device
        .build_output_stream(
            settings.config,
            move |out: &mut [T], info: &cpal::OutputCallbackInfo| {
                let Some(Parts {
                    player,
                    recorder,
                    faults,
                }) = &mut parts.0
                else {
                    // unreachable: only the lease's drop takes them
                    out.fill(T::EQUILIBRIUM);
                    return;
                };
                let start = Instant::now();
                let at = info.timestamp();
                let output = at.playback.duration_since(at.callback);
                let mut timing_dropped = 0;
                let tally = render(out, channels, player, &mut |events| {
                    if let Some(recorder) = recorder {
                        timing_dropped += recorder.applied(events, start, output);
                    }
                });
                if let Some(recorder) = recorder {
                    timing_dropped += recorder.output(output);
                }
                stats
                    .output_us
                    .store(output.as_micros() as u32, Ordering::Relaxed);
                if timing_dropped > 0 {
                    stats
                        .timing_dropped
                        .fetch_add(timing_dropped, Ordering::Relaxed);
                }

                let used_us = start.elapsed().as_micros() as u32;
                account(&stats, faults, &tally, used_us, sample_rate);
            },
            // counted and kept as a kind, not printed: the tui owns the
            // screen, and this may run on the audio thread
            move |error| {
                if let Some(faults) = &mut errors.0 {
                    stream_error(&error_stats, faults, &error, Fault::OutputAudio);
                }
            },
            None,
        )
        .map_err(|source| Error::Stream {
            buffer: settings.buffer,
            source,
        })?;
    stream.play().map_err(|source| Error::Play { source })?;
    Ok(stream)
}

#[cfg(test)]
mod tests;
