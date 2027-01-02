//! `output.audio`: the default output device and the stream the player
//! renders into.

use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;

use crate::audio::device::{buffer_size, default_device, frames, readable, stream_error, Slot};
use crate::audio::events;
use crate::audio::realtime::{self, Ask, Promoter};
use crate::audio::render::{fill, Tally};
use crate::audio::{Error, Fault, Faults, Player, Recorder, Reopen, Reporter, Running, Stats};
use crate::input;
use crate::input::audio::Input;
use crate::spec::{BufferConfig, BufferOrigin, RealtimeConfig, StreamName, WatchdogConfig};

/// A negotiated output device, ready to build a stream on.
pub struct Device {
    pub(crate) device: cpal::Device,
    /// as the platform describes it; empty when it does not
    pub name: String,
    pub(crate) config: cpal::SupportedStreamConfig,
    pub(crate) buffer: cpal::BufferSize,
    pub sample_rate: u32,
    pub channels: usize,
    /// the same device's input, when it has one dawesome can read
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

/// None would leave the callback no frames to fill.
fn channels(count: u16) -> Result<usize, Error> {
    let width = usize::from(count);
    if width == 0 || width > SCRATCH {
        return Err(Error::Channels {
            channels: count,
            max: SCRATCH,
        });
    }
    Ok(width)
}

/// Open the default output device, asking for `buffer_frames` per callback
/// if given. Separated from playback so every view and command negotiates
/// the device the same way.
pub fn open(buffer_frames: Option<u32>, source: BufferOrigin) -> Result<Device, Error> {
    let device = default_device()?;
    let config = device
        .default_output_config()
        .map_err(|source| Error::Config { source })?;
    let format = config.sample_format();
    if !readable(format) {
        return Err(Error::Format { format });
    }
    let channels = channels(config.channels())?;

    let buffer = buffer_size(buffer_frames, config.buffer_size())?;

    let sample_rate = config.sample_rate();
    let name = device
        .description()
        .map(|description| description.name().to_string())
        .unwrap_or_default();
    events::negotiated(
        StreamName::OutputAudio,
        &name,
        sample_rate,
        channels,
        format.into(),
        frames(buffer),
        source,
    );
    let input = input::audio::negotiate(&device, &name, buffer_frames, source);

    Ok(Device {
        device,
        name,
        config,
        buffer,
        sample_rate,
        channels,
        input,
    })
}

/// Build and start a stream that drives `player`, reporting into `stats`
/// and `faults`, and into `recorder` when one is given, beside `input`
/// when there is one, on a thread that reopens either per `watchdog` when
/// it stalls, stepping both through `buffer`'s sizes, with the callback
/// thread promoted per `realtime`. Returns once the output has opened; an
/// input that cannot start is counted and pushed as a fault, and the
/// output plays on without it.
#[allow(clippy::too_many_arguments)]
pub fn stream(
    output: &Device,
    player: Player,
    stats: Arc<Stats>,
    recorder: Option<Recorder>,
    faults: &mut Faults,
    input: Option<Input>,
    watchdog: WatchdogConfig,
    buffer: BufferConfig,
    realtime: RealtimeConfig,
) -> Result<Running, Error> {
    // cpal may call the error handler on a thread other than the
    // callback's, so each gets its own ring
    let parts = Parts {
        player,
        recorder,
        faults: faults.ring(),
        errors: faults.ring(),
    };
    faults.device.clone_from(&output.name);
    let settings = Settings::from(output);
    let sample_rate = settings.sample_rate;
    let watched = Arc::clone(&stats);
    let input = input.map(|input| {
        input.promoted(promoter(
            realtime,
            Arc::clone(&stats),
            StreamName::InputAudio,
        ))
    });
    let promoter = promoter(realtime, Arc::clone(&stats), StreamName::OutputAudio);
    let open = move || {
        let mut output = Output {
            settings,
            stream: None,
            stats,
            parts: Slot::new(parts),
            input,
            promoter,
        };
        output.start()?;
        if let Some(input) = &mut output.input {
            if let Err(error) = input.start() {
                events::input_failed(&output.settings.name, &error.to_string());
                if let Error::Input { source } = &error {
                    input.failed(source);
                }
                output.input = None;
            }
        }
        Ok(output)
    };
    crate::audio::watchdog::spawn(open, watched, watchdog, buffer, sample_rate)
}

/// `stream`'s helper for `config`, or none when priority 0 turns it off or
/// the helper cannot start.
fn promoter(config: RealtimeConfig, stats: Arc<Stats>, stream: StreamName) -> Option<Promoter> {
    if config.priority == 0 {
        return None;
    }
    let request = realtime::Request {
        priority: config.priority,
        cpu_limit: config.cpu_limit,
        recover: config.recover,
        demotions_max: config.demotions_max,
    };
    Promoter::spawn(request, stats, stream)
        .map_err(|error| realtime::helper_failed(stream, &error))
        .ok()
}

/// A playing output.audio stream, and input.audio when there is one,
/// which can each be dropped and opened again with the same parts.
pub struct Output {
    settings: Settings,
    stream: Option<cpal::Stream>,
    stats: Arc<Stats>,
    /// shared with the stream's callbacks, so the player can be taken back
    /// from a stream that has stopped calling them
    parts: Slot<Parts>,
    input: Option<Input>,
    /// promotes each new stream's callback thread
    promoter: Option<Promoter>,
}

impl Output {
    fn start(&mut self) -> Result<(), Error> {
        let asked = match self.settings.buffer {
            cpal::BufferSize::Fixed(frames) => frames,
            cpal::BufferSize::Default => 0,
        };
        self.stats.asked_frames.store(asked, Ordering::Relaxed);
        let parts = self.parts.take().ok_or(Error::Held)?;
        // a new slot, so the old callbacks find theirs empty if they wake
        self.parts = Slot::new(parts);
        let parts = self.parts.clone();
        let stats = Arc::clone(&self.stats);
        let settings = &self.settings;
        let ask = self.promoter.as_ref().map(Promoter::ask);
        self.stream = Some(match settings.format {
            SampleFormat::I16 => build::<i16>(settings, parts, stats, ask, convert),
            SampleFormat::I32 => build::<i32>(settings, parts, stats, ask, convert),
            _ => build::<f32>(settings, parts, stats, ask, direct),
        }?);
        Ok(())
    }
}

impl Reopen for Output {
    type Stream = cpal::Stream;

    fn input(&self) -> bool {
        self.input.is_some()
    }

    fn take(&mut self, stream: StreamName) -> Option<cpal::Stream> {
        match (stream, &mut self.input) {
            (StreamName::InputAudio, Some(input)) => input.take(),
            (StreamName::InputAudio, None) => None,
            _ => self.stream.take(),
        }
    }

    // `Error::Held` only while a callback has the parts locked
    fn open(&mut self, stream: StreamName) -> Result<(), Error> {
        match (stream, &mut self.input) {
            (StreamName::InputAudio, Some(input)) => input.start(),
            (StreamName::InputAudio, None) => Ok(()),
            _ => self.start(),
        }
    }

    fn device(&self) -> &str {
        &self.settings.name
    }

    fn buffer(&self) -> Option<u32> {
        match self.settings.buffer {
            cpal::BufferSize::Fixed(frames) => Some(frames),
            cpal::BufferSize::Default => None,
        }
    }

    fn asked(&self, stream: StreamName) -> Option<u32> {
        match (stream, &self.input) {
            (StreamName::InputAudio, Some(input)) => input.asked(),
            _ => self.buffer(),
        }
    }

    // one size for both: the least of the device's maxima caps it, so the
    // input is never left behind the output
    fn fit(&self, frames: u32) -> u32 {
        let most = [
            self.settings.most,
            self.input.as_ref().and_then(Input::most),
        ];
        most.into_iter().flatten().fold(frames, u32::min)
    }

    fn resize(&mut self, frames: u32) {
        self.settings.buffer = cpal::BufferSize::Fixed(frames);
        self.settings.config.buffer_size = self.settings.buffer;
        if let Some(input) = &mut self.input {
            input.resize(frames);
        }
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
    /// the most frames the device takes, when it says
    most: Option<u32>,
}

impl From<&Device> for Settings {
    fn from(output: &Device) -> Self {
        Self {
            device: output.device.clone(),
            name: output.name.clone(),
            config: cpal::StreamConfig {
                buffer_size: output.buffer,
                ..output.config.config()
            },
            format: output.config.sample_format(),
            channels: output.channels,
            sample_rate: output.sample_rate,
            buffer: output.buffer,
            most: match *output.config.buffer_size() {
                cpal::SupportedBufferSize::Range { max, .. } => Some(max),
                _ => None,
            },
        }
    }
}

/// What the callbacks own.
struct Parts {
    player: Player,
    recorder: Option<Recorder>,
    faults: Reporter,
    /// the error callback's
    errors: Reporter,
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
        tally.instrument_tee_dropped += part.instrument_tee_dropped;
    }
    tally
}

/// Count one callback's `tally` into `stats`, given the `used_us` it took
/// and the `queued_us` of audio ahead of it when called, and push a fault
/// for each thing that went wrong.
fn account(
    stats: &Stats,
    faults: &mut Reporter,
    tally: &Tally,
    used_us: u32,
    queued_us: u32,
    sample_rate: u32,
) {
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
    stats
        .instrument_tee_dropped
        .fetch_add(tally.instrument_tee_dropped, Ordering::Relaxed);
    if tally.instrument_tee_dropped > 0 {
        faults.push(Fault::InstrumentTeeDropped {
            frames: tally.instrument_tee_dropped,
        });
    }

    stats.callback_us_max.fetch_max(used_us, Ordering::Relaxed);
    stats.callback_us.store(used_us, Ordering::Relaxed);
    stats.streak.store(0, Ordering::Relaxed);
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
                stream: StreamName::OutputAudio,
                used_us,
                budget_us: budget_us as u32,
            });
        }
    }

    // a deadline overrun measures only the callback; the margin also
    // shrinks when the callback starts late. through a sound server the
    // queue is the plugin's, so a dropout downstream can come with a
    // positive margin: the driver's underrun, not this, reports the gap.
    // nothing queued is cpal filling before the device starts.
    if queued_us > 0 {
        let margin_us = i64::from(queued_us) - i64::from(used_us);
        stats
            .margin_us_min
            .record(margin_us.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32);
    }
}

fn build<T>(
    settings: &Settings,
    parts: Slot<Parts>,
    stats: Arc<Stats>,
    ask: Option<Ask>,
    render: fn(&mut [T], usize, &mut Player, &mut Applied) -> Tally,
) -> Result<cpal::Stream, Error>
where
    T: SizedSample + 'static,
{
    let channels = settings.channels;
    let sample_rate = settings.sample_rate;
    let error_stats = Arc::clone(&stats);
    let error_parts = parts.clone();
    // each stream runs its callback on a thread of its own
    let mut ask = ask;
    let stream = settings
        .device
        .build_output_stream(
            settings.config,
            move |out: &mut [T], info: &cpal::OutputCallbackInfo| {
                if let Some(ask) = ask.take() {
                    ask.current_thread();
                }
                // locked only while the watchdog takes them back
                let Ok(mut held) = parts.0.try_lock() else {
                    out.fill(T::EQUILIBRIUM);
                    return;
                };
                let Some(Parts {
                    player,
                    recorder,
                    faults,
                    ..
                }) = held.as_mut()
                else {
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
                    faults.push(Fault::TimingDropped {
                        records: timing_dropped,
                    });
                }

                let used_us = start.elapsed().as_micros() as u32;
                let queued_us = output.as_micros() as u32;
                account(&stats, faults, &tally, used_us, queued_us, sample_rate);
            },
            // counted and kept as a kind, not printed: the tui owns the
            // screen, and this may run on the audio thread
            move |error| {
                let mut held = error_parts.0.try_lock();
                match held.as_mut().ok().and_then(|held| held.as_mut()) {
                    Some(parts) => {
                        stream_error(
                            &error_stats,
                            &mut parts.errors,
                            &error,
                            StreamName::OutputAudio,
                        );
                    }
                    // the count is kept even when the record cannot be
                    None => {
                        error_stats.errors.fetch_add(1, Ordering::Relaxed);
                    }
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
