//! A `daw.input.midi` input, read into a [`MidiInput`].

use super::error::PathSegment;
use super::{field, module, schema, structure, Error, ErrorKind};
use std::collections::HashMap;

use crate::spec::{Device, MidiInput, MidiNotes};

/// `table`'s device and channel. Its instruments are left for the caller,
/// which bakes them.
pub(super) fn input(lua: &mlua::Lua, table: &mlua::Table) -> Result<MidiInput, Error> {
    schema::MIDI.check(table, None)?;
    let require: mlua::Function = lua.globals().get(field::REQUIRE)?;
    let midi: mlua::Table = require.call(module::MIDI)?;
    let auto: mlua::Table = midi.get::<mlua::Table>(field::DEVICE)?.get(field::AUTO)?;
    let device: mlua::Table = table.get(field::DEVICE)?;
    let device = if device.to_pointer() == auto.to_pointer() {
        Device::Auto
    } else {
        schema::DEVICE.check(&device, None)?;
        let name: String = device.get(field::NAME)?;
        // an empty name is held by every device's, so it would pick any
        if name.trim().is_empty() {
            let at = structure::made_at(&device)?;
            return Err(Error::from(ErrorKind::DeviceName)
                .within_made(PathSegment::Field("device".to_string()), at.as_deref())
                .made_at(at.as_deref()));
        }
        Device::Named(name)
    };
    // checked a whole number 1 to 16 by the schema
    let channel = table
        .get::<Option<f64>>(field::CHANNEL)?
        .map(|channel| channel as u8);
    let layout: mlua::Table = table.get(field::LAYOUT)?;
    let notes = match layout.get::<Option<HashMap<i64, f64>>>(field::NOTES)? {
        None => MidiNotes::pressed(),
        Some(map) => {
            let mut notes = MidiNotes([None; 128]);
            for (key, note) in map {
                let fits = |n: f64| n.fract() == 0.0 && (0.0..=127.0).contains(&n);
                if !(fits(key as f64) && fits(note)) {
                    return Err(Error::from(ErrorKind::NoteRange {
                        key: key.to_string(),
                        value: note,
                    })
                    .within(PathSegment::Field(field::NOTES.to_string()))
                    .within(PathSegment::Field(field::LAYOUT.to_string())));
                }
                notes.0[key as usize] = Some(note as u8);
            }
            notes
        }
    };
    Ok(MidiInput {
        device,
        channel,
        instruments: Vec::new(),
        notes,
        root: super::root(table)?,
    })
}
