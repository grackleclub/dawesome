//! The monitor settings: what each reads under `monitor`, and which each
//! node starts with under `tui.show`.

use crate::graph::Monitor;
use std::time::Duration;

use super::{field, Error, ErrorKind};
use crate::spec::{Scale, Show, Tolerances};

/// `table` is the user's file, not yet complete.
pub(super) fn check(table: &mlua::Table) -> Result<(), Error> {
    use crate::script::schema;
    let Some(monitor) = table.get::<Option<mlua::Table>>(field::MONITOR)? else {
        return Ok(());
    };
    schema::CONFIG_MONITOR.check(&monitor, None)?;
    let groups = [
        (field::PEAK, &schema::CONFIG_PEAK),
        (field::SCOPE, &schema::CONFIG_SCOPE),
        (field::SPECTRUM, &schema::CONFIG_SPECTRUM),
        (field::TUNER, &schema::CONFIG_TUNER),
    ];
    for (key, schema) in groups {
        if let Some(group) = monitor.get::<Option<mlua::Table>>(key)? {
            schema.check(&group, None)?;
        }
    }
    Ok(())
}

/// `tui` is the user's table, not yet complete.
pub(super) fn check_show(tui: &mlua::Table) -> Result<(), Error> {
    if let Some(show) = tui.get::<Option<mlua::Table>>(field::SHOW)? {
        crate::script::schema::CONFIG_SHOW.check(&show, None)?;
    }
    Ok(())
}

pub(super) fn shown(lua: &mlua::Lua, tui: &mlua::Table) -> Result<Show, Error> {
    let show: mlua::Table = tui.get(field::SHOW)?;
    Ok(Show {
        voice: listed(lua, &show, field::VOICE)?,
        through: listed(lua, &show, field::THROUGH)?,
        out: listed(lua, &show, field::OUT)?,
    })
}

/// `monitor` is the complete `monitor` table, as are those below.
pub(super) fn tuner_interval(monitor: &mlua::Table) -> Result<Duration, Error> {
    let tuner: mlua::Table = monitor.get(field::TUNER)?;
    let ms: f64 = tuner.get(field::DETECT_INTERVAL)?;
    Ok(Duration::from_secs_f64(ms / 1000.0))
}

pub(super) fn tuner_range(monitor: &mlua::Table) -> Result<(f32, f32), Error> {
    let tuner: mlua::Table = monitor.get(field::TUNER)?;
    let (low, high) = super::ordered(&tuner, TUNER, field::LOW, field::HIGH)?;
    Ok((low as f32, high as f32))
}

pub(super) fn tolerances(monitor: &mlua::Table) -> Result<Tolerances, Error> {
    let tuner: mlua::Table = monitor.get(field::TUNER)?;
    let (exact, _) = super::ordered(&tuner, TUNER, field::EXACT, field::NEAR)?;
    let (near, off) = super::ordered(&tuner, TUNER, field::NEAR, field::OFF)?;
    Ok(Tolerances {
        exact: exact as f32,
        near: near as f32,
        off: off as f32,
    })
}

pub(super) fn scale(monitor: &mlua::Table) -> Result<Scale, Error> {
    let tuner: mlua::Table = monitor.get(field::TUNER)?;
    let (fine, _) = super::ordered(&tuner, TUNER, field::FINE, field::TICK)?;
    let (tick, span) = super::ordered(&tuner, TUNER, field::TICK, field::SPAN)?;
    Ok(Scale {
        span: span as u16,
        tick: tick as u16,
        fine: fine as u16,
        zoom: tuner.get(field::ZOOM)?,
    })
}

/// A number under `monitor.tuner`.
pub(super) fn tuner(monitor: &mlua::Table, key: &str) -> Result<f32, Error> {
    let tuner: mlua::Table = monitor.get(field::TUNER)?;
    Ok(tuner.get::<f64>(key)? as f32)
}

pub(super) fn peak_warn(monitor: &mlua::Table) -> Result<f32, Error> {
    let peak: mlua::Table = monitor.get(field::PEAK)?;
    Ok(peak.get::<f64>(field::WARN)? as f32)
}

const TUNER: &str = "settings.lua monitor tuner";

fn listed(lua: &mlua::Lua, show: &mlua::Table, key: &str) -> Result<[bool; Monitor::COUNT], Error> {
    let value: mlua::Value = show.get(key)?;
    crate::script::monitors::shown(lua, &value)?.map_err(|got| {
        ErrorKind::MonitorShow {
            field: format!("tui.show.{key}"),
            got,
        }
        .into()
    })
}
