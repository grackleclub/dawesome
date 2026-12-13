//! A `synth.input.midi` source, read into a [`MidiSource`].

use super::{field, module, schema, structure, Error};
use crate::spec::{Device, MidiSource};

/// `table`'s device and channel. Its instruments are left for the caller,
/// which bakes them.
pub(super) fn source(lua: &mlua::Lua, table: &mlua::Table) -> Result<MidiSource, Error> {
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
            let what = match structure::made_at(&device)? {
                Some(at) => format!("device made at {at}"),
                None => "device".to_string(),
            };
            return Err(Error::DeviceName { what });
        }
        Device::Named(name)
    };
    // checked a whole number 1 to 16 by the schema
    let channel = table
        .get::<Option<f64>>(field::CHANNEL)?
        .map(|channel| channel as u8);
    Ok(MidiSource {
        device,
        channel,
        instruments: Vec::new(),
    })
}
