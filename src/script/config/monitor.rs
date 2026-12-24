//! The monitor settings under `tui.monitor`.

use crate::graph::Monitor;
use std::time::Duration;

use super::{field, Error, ErrorKind};
use crate::spec::Show;

/// `tui` is the user's table, not yet complete.
pub(super) fn check(tui: &mlua::Table) -> Result<(), Error> {
    use crate::script::schema;
    let Some(monitor) = tui.get::<Option<mlua::Table>>(field::MONITOR)? else {
        return Ok(());
    };
    schema::CONFIG_MONITOR.check(&monitor, None)?;
    if let Some(show) = monitor.get::<Option<mlua::Table>>(field::SHOW)? {
        schema::CONFIG_MONITOR_SHOW.check(&show, None)?;
    }
    Ok(())
}

pub(super) fn shown(lua: &mlua::Lua, tui: &mlua::Table) -> Result<Show, Error> {
    let monitor: mlua::Table = tui.get(field::MONITOR)?;
    let show: mlua::Table = monitor.get(field::SHOW)?;
    Ok(Show {
        voice: listed(lua, &show, field::VOICE)?,
        through: listed(lua, &show, field::THROUGH)?,
        out: listed(lua, &show, field::OUT)?,
    })
}

pub(super) fn tuner_interval(tui: &mlua::Table) -> Result<Duration, Error> {
    let monitor: mlua::Table = tui.get(field::MONITOR)?;
    let ms: f64 = monitor.get(field::TUNER_INTERVAL)?;
    Ok(Duration::from_secs_f64(ms / 1000.0))
}

pub(super) fn tuner_range(tui: &mlua::Table) -> Result<(f32, f32), Error> {
    let monitor: mlua::Table = tui.get(field::MONITOR)?;
    let (low, high) = super::ordered(&monitor, MONITOR, field::TUNER_LOW, field::TUNER_HIGH)?;
    Ok((low as f32, high as f32))
}

pub(super) fn peak_warn(tui: &mlua::Table) -> Result<f32, Error> {
    let monitor: mlua::Table = tui.get(field::MONITOR)?;
    Ok(monitor.get::<f64>(field::PEAK_WARN)? as f32)
}

const MONITOR: &str = "settings.lua tui monitor";

fn listed(lua: &mlua::Lua, show: &mlua::Table, key: &str) -> Result<[bool; Monitor::COUNT], Error> {
    let value: mlua::Value = show.get(key)?;
    crate::script::monitors::shown(lua, &value)?.map_err(|got| {
        ErrorKind::MonitorShow {
            field: format!("tui.monitor.show.{key}"),
            got,
        }
        .into()
    })
}
