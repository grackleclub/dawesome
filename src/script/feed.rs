use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::Context;

use super::bake::bake_instrument;
use super::{field, Error};
use crate::spec::{Diagnostic, DiagnosticKind, Event, Instrument, Report, Sequence};

/// One note of a sequence, read once its table is checked.
struct Note {
    step: usize,
    pitch: u8,
    instrument: usize,
    duration: f64,
    velocity: u8,
}

/// One baked instrument, before its label is known to be unique.
struct Baked {
    label: String,
    at: Option<String>,
    report: Report,
}

/// Everything the scene's `play` bakes into: each distinct instrument once,
/// in the order the notes first reach it, and every event on one clock.
pub(super) struct Played {
    pub(super) instruments: Vec<Instrument>,
    baked: Vec<Baked>,
    /// an instrument's table to its index; identity is the table itself
    index: HashMap<*const std::ffi::c_void, usize>,
    /// the user's custom folder, whose files label their instruments
    custom: Option<PathBuf>,
    pub(super) events: Vec<(u64, Event)>,
    pub(super) sequences: Vec<Sequence>,
    /// samples until the last step of the longest sequence ends
    pub(super) steps_end: u64,
}

impl Played {
    pub(super) fn new(custom: Option<&Path>) -> Self {
        Self {
            instruments: Vec::new(),
            baked: Vec::new(),
            index: HashMap::new(),
            custom: custom.map(Path::to_path_buf),
            events: Vec::new(),
            sequences: Vec::new(),
            steps_end: 0,
        }
    }

    /// Samples until every note has finished its release.
    pub(super) fn total_samples(&self, sample_rate: u32) -> u64 {
        let tail = self
            .instruments
            .iter()
            .map(|v| v.release().samples(f64::from(sample_rate)) as u64)
            .max()
            .unwrap_or(0);
        self.steps_end + tail
    }

    /// One report per instrument, in index order. Two instruments with the
    /// same label are told apart by the line that built each.
    pub(super) fn reports(&mut self) -> Vec<(String, Report)> {
        let mut count: HashMap<String, usize> = HashMap::new();
        for baked in &self.baked {
            *count.entry(baked.label.clone()).or_default() += 1;
        }
        self.baked
            .drain(..)
            .map(|baked| {
                let label = match &baked.at {
                    Some(at) if count[&baked.label] > 1 && *at != baked.label => {
                        format!("{} ({at})", baked.label)
                    }
                    _ => baked.label,
                };
                (label, baked.report)
            })
            .collect()
    }

    /// A warning when the scene reaches more than `most` instruments, which
    /// is usually one built per note rather than once.
    pub(super) fn diagnostics(&self, most: usize) -> Vec<Diagnostic> {
        let built = self.instruments.len();
        if built <= most {
            return Vec::new();
        }
        vec![Diagnostic::new(
            DiagnosticKind::Build,
            format!(
                "the scene plays {built} instruments, more than {most}; each call to \
                 synth.instrument is a new one, so build it once and keep it in a `local`"
            ),
        )]
    }

    /// The index of the instrument `table`, baking it the first time it is
    /// reached.
    pub(super) fn instrument(
        &mut self,
        lua: &mlua::Lua,
        table: mlua::Table,
        sample_rate: u32,
    ) -> anyhow::Result<usize> {
        let key = table.to_pointer();
        if let Some(&index) = self.index.get(&key) {
            return Ok(index);
        }
        let at = super::structure::made_at(&table)?;
        let name = match table.raw_get(field::NAME)? {
            mlua::Value::String(name) => Some(name.to_str()?.to_string()),
            _ => None,
        };
        let label = label(name, at.as_deref(), self.custom.as_deref());
        let (instrument, mut report) = lua
            .unpack(mlua::Value::Table(table))
            .map_err(Error::from)
            .and_then(|spec| bake_instrument(spec, sample_rate))
            .with_context(|| format!("instrument `{label}`"))?;
        locate(&mut report.diagnostics, at.clone());
        let index = self.instruments.len();
        self.index.insert(key, index);
        self.instruments.push(instrument);
        self.baked.push(Baked { label, at, report });
        Ok(index)
    }

    /// Adds one sequence of the scene's `play`, started at sample 0 with
    /// every other.
    pub(super) fn sequence(
        &mut self,
        lua: &mlua::Lua,
        table: &mlua::Table,
        bpm: f64,
        sample_rate: u32,
    ) -> anyhow::Result<()> {
        super::schema::SEQUENCE.check(table, None)?;
        let steps: mlua::Table = table.get(field::STEPS)?;
        // checked positive by schema::SEQUENCE
        let division: f64 = table.get(field::DIVISION)?;
        // one step, in samples. `duration` is measured in steps, not beats,
        // so the grid and the gate length share a unit.
        let step_len = sample_rate as f64 * 60.0 / bpm / division;

        // `synth.sequence` resolves each step to the list of notes it starts
        let mut notes = Vec::new();
        let mut count = 0;
        for (step, started) in steps.sequence_values::<mlua::Table>().enumerate() {
            count += 1;
            for note in started?.sequence_values::<mlua::Table>() {
                let note = note?;
                super::schema::NOTE.check(&note, None)?;
                let instrument = self.instrument(lua, note.get(field::INSTRUMENT)?, sample_rate)?;
                notes.push(Note {
                    step,
                    pitch: note.get(field::NOTE)?,
                    instrument,
                    duration: note.get(field::DURATION)?,
                    velocity: note.get(field::VELOCITY)?,
                });
            }
        }

        let events = &mut self.events;
        for (position, note) in notes.iter().enumerate() {
            let start = (step_len * note.step as f64) as u64;
            events.push((
                start,
                Event::NoteOn {
                    instrument: note.instrument,
                    note: note.pitch,
                    velocity: note.velocity,
                },
            ));

            let ends = start + (step_len * note.duration) as u64;

            // A retrigger of the same pitch on the same instrument takes this
            // note's voice, so an Off landing after it would release the new
            // note. Any other later note leaves this Off correct: it either
            // releases a voice still sounding or names one already stolen.
            let retrigger = notes[position + 1..]
                .iter()
                .find(|later| later.pitch == note.pitch && later.instrument == note.instrument)
                .map(|later| (step_len * later.step as f64) as u64);
            if retrigger.is_none_or(|next| ends < next) {
                events.push((
                    ends,
                    Event::NoteOff {
                        instrument: note.instrument,
                        note: note.pitch,
                    },
                ));
            }
        }

        // stable, so events at one sample keep the order each sequence gave
        events.sort_by_key(|(at, _)| *at);
        self.steps_end = self.steps_end.max((step_len * count as f64) as u64);
        self.sequences.push(Sequence {
            division: division as f32,
            step_ms: (step_len * 1000.0 / sample_rate as f64) as f32,
            steps: count,
            chain: table.get(field::CHAIN).unwrap_or(0),
            loops: table.get(field::LOOP).unwrap_or(1),
        });
        Ok(())
    }
}

/// What reports call an instrument: its `name`, else the custom file it
/// came from, else the line that built it.
fn label(name: Option<String>, at: Option<&str>, custom: Option<&Path>) -> String {
    if let Some(name) = name {
        return name;
    }
    let Some(at) = at else {
        return field::INSTRUMENT.to_string();
    };
    // a module's own return is placed by its path alone, with no line
    let file = match at.rsplit_once(':') {
        Some((file, line)) if line.chars().all(|c| c.is_ascii_digit()) => file,
        _ => at,
    };
    let file = Path::new(file);
    match (custom, file.file_stem()) {
        (Some(custom), Some(stem)) if file.starts_with(custom) => stem.to_string_lossy().into(),
        _ => at.to_string(),
    }
}

/// Gives every diagnostic without a place the line that built its value.
pub(super) fn locate(diagnostics: &mut [Diagnostic], at: Option<String>) {
    for diagnostic in diagnostics {
        diagnostic.at = diagnostic.at.take().or_else(|| at.clone());
    }
}
