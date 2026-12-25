use super::*;
use crate::audio::effect::BUDGET;
use crate::spec::{CutoffMod, Filter, Kind, Lfo, Segment, Unit, Wavetable};

mod effect;
mod envelope;
mod fill;
mod filters;
mod notes;
mod voices;
mod wavetable;

/// A stage that plays `along` one point per sample at the 4 Hz test
/// rate, so each sample reads a point exactly.
fn stage(along: &[f32]) -> Segment {
    let mut curve = along.to_vec();
    curve.push(1.0);
    Segment {
        curve,
        ms: along.len() as f64 * 250.0,
    }
}

/// What `Instrument::new` takes, so a test can change one part.
struct Parts {
    wave: Wavetable,
    attack: Segment,
    decay: Segment,
    sustain_level: f32,
    release: Segment,
    voice_count: usize,
}

impl Parts {
    fn build(self) -> Instrument {
        Instrument::new(
            self.wave,
            self.attack,
            self.decay,
            self.sustain_level,
            self.release,
            self.voice_count,
            std::time::Duration::from_millis(5),
        )
        .unwrap()
    }

    fn unchecked(self) -> Instrument {
        Instrument::unchecked(
            self.wave,
            self.attack,
            self.decay,
            self.sustain_level,
            self.release,
            self.voice_count,
            std::time::Duration::from_millis(5),
        )
    }
}

// 4-entry wave so interpolation is checkable by hand
fn parts() -> Parts {
    Parts {
        wave: vec![0.0, 1.0, 0.0, -1.0].into(),
        attack: stage(&[0.0, 0.5]),
        decay: stage(&[0.0, 0.5]), // 1.0, 0.85
        sustain_level: 0.7,
        release: stage(&[0.0, 0.5]), // 0.7, 0.35
        voice_count: 1,
    }
}

fn instrument() -> Instrument {
    parts().build()
}

// 4 Hz sample rate makes hold = 1s exactly 4 samples
fn note(instrument: Instrument) -> Note {
    Note::new(
        Arc::new(instrument),
        1.0,
        1.0,
        4.0,
        Some(Duration::from_secs(1)),
    )
}

// an instrument whose envelope holds 1.0 forever, so fill() output is the
// waveform alone and easy to predict
fn flat() -> Parts {
    Parts {
        wave: vec![0.25, 0.5, 0.75, 1.0].into(),
        attack: stage(&[]),
        decay: stage(&[]),
        sustain_level: 1.0,
        release: stage(&[]),
        voice_count: 1,
    }
}

fn flat_instrument() -> Instrument {
    flat().build()
}

// a Player whose timeline is a single note-on at sample 0
// freqs[1] = 1.0 so step is 1/4 of the table per sample at rate 4.0
fn freqs() -> Freqs {
    Freqs::unchecked(hz())
}

fn hz() -> [f32; 128] {
    let mut hz = [0.0; 128];
    hz[1] = 1.0;
    hz
}

fn live(instruments: Vec<Instrument>, events: rtrb::Consumer<Event>) -> Feed {
    Feed::Live {
        instruments,
        events: vec![events],
    }
}

fn player(instrument: Instrument) -> Player {
    Player::new(
        Feed::Timeline(Timeline {
            instruments: vec![instrument],
            events: vec![(
                0,
                Event::NoteOn {
                    instrument: 0,
                    note: 1,
                    velocity: 127,
                    root: None,
                },
            )],
            total_samples: 64,
        }),
        freqs(),
        4.0,
    )
}

// A live player on flat_instrument with `voice_count` voices. Only
// freqs[1] is nonzero, so any other note holds still at wave[0] = 0.25.
fn pooled(voice_count: usize) -> (rtrb::Producer<Event>, Player) {
    let (tx, rx) = rtrb::RingBuffer::<Event>::new(8);
    let instrument = Parts {
        voice_count,
        ..flat()
    };
    (
        tx,
        Player::new(live(vec![instrument.build()], rx), freqs(), 4.0),
    )
}

fn on(note: u8) -> Event {
    Event::NoteOn {
        instrument: 0,
        note,
        velocity: 127,
        root: None,
    }
}

fn off(note: u8) -> Event {
    Event::NoteOff {
        instrument: 0,
        note,
    }
}

// Two flat instruments, and one note-on at sample 0 for `instrument`.
fn two_instrument_player_with_note_on(instrument: usize) -> Player {
    Player::new(
        Feed::Timeline(Timeline {
            instruments: vec![flat_instrument(), flat_instrument()],
            events: vec![(
                0,
                Event::NoteOn {
                    instrument,
                    note: 1,
                    velocity: 127,
                    root: None,
                },
            )],
            total_samples: 64,
        }),
        freqs(),
        4.0,
    )
}
