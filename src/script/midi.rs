//! A `daw.input.midi` input, read into a [`MidiInput`].

use super::error::PathSegment;
use super::{field, module, schema, structure, Error, ErrorKind};
use crate::spec::{Device, MidiInput};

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
    // checked a whole number -1 to 7 by the schema
    let octave = table.get::<f64>(field::OCTAVE)? as i8;
    Ok(MidiInput {
        device,
        channel,
        instruments: Vec::new(),
        octave,
    })
}
