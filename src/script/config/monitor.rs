//! The tree view's monitor settings under `tui.monitor`: each floor a
//! `{ width, height }` pair, each show a string of monitor letters, and
//! the tuner's interval.

use std::time::Duration;

use super::{field, Error, ErrorKind};
use crate::spec::Show;

/// A monitor's letter in a `show` string, in the order the config indexes
/// monitors: scope, spectrum, gain, tuner.
const LETTERS: [char; 4] = ['o', 's', 'g', 't'];

/// The monitors whose floors the config sets, in index order.
const FLOORS: [&str; 4] = [field::SCOPE, field::SPECTRUM, field::GAIN, field::TUNER];

/// Checks the tables under `tui.monitor`, `tui` being a table read from
/// the user's file, and so not yet complete.
pub(super) fn check(tui: &mlua::Table) -> Result<(), Error> {
    use crate::script::schema;
    let Some(monitor) = tui.get::<Option<mlua::Table>>(field::MONITOR)? else {
        return Ok(());
    };
    schema::CONFIG_MONITOR.check(&monitor, None)?;
    if let Some(floor) = monitor.get::<Option<mlua::Table>>(field::FLOOR)? {
        schema::CONFIG_MONITOR_FLOOR.check(&floor, None)?;
    }
    if let Some(show) = monitor.get::<Option<mlua::Table>>(field::SHOW)? {
        schema::CONFIG_MONITOR_SHOW.check(&show, None)?;
    }
    Ok(())
}

/// Each monitor's floor in cells, from a complete `tui`.
pub(super) fn floors(tui: &mlua::Table) -> Result<[(u16, u16); 4], Error> {
    let monitor: mlua::Table = tui.get(field::MONITOR)?;
    let floor: mlua::Table = monitor.get(field::FLOOR)?;
    let mut cells = [(0, 0); 4];
    for (cell, key) in cells.iter_mut().zip(FLOORS) {
        *cell = pair(&floor, key)?;
    }
    Ok(cells)
}

/// The monitors each kind of node shows at start, from a complete `tui`.
pub(super) fn shown(tui: &mlua::Table) -> Result<Show, Error> {
    let monitor: mlua::Table = tui.get(field::MONITOR)?;
    let show: mlua::Table = monitor.get(field::SHOW)?;
    Ok(Show {
        voice: letters(&show, field::VOICE)?,
        through: letters(&show, field::THROUGH)?,
        out: letters(&show, field::OUT)?,
    })
}

/// The time between a tuner's pitch detections, from a complete `tui`.
pub(super) fn tuner_interval(tui: &mlua::Table) -> Result<Duration, Error> {
    let monitor: mlua::Table = tui.get(field::MONITOR)?;
    let ms: f64 = monitor.get(field::TUNER_INTERVAL)?;
    Ok(Duration::from_secs_f64(ms / 1000.0))
}

fn pair(floor: &mlua::Table, key: &str) -> Result<(u16, u16), Error> {
    let table: mlua::Table = floor.get(key)?;
    let cell = |at: usize| table.raw_get::<Option<u16>>(at).ok().flatten();
    match (table.raw_len(), cell(1), cell(2)) {
        (2, Some(width), Some(height)) => Ok((width, height)),
        _ => {
            let floor = ErrorKind::MonitorFloor {
                field: format!("tui.monitor.floor.{key}"),
                got: crate::script::schema::shown(&mlua::Value::Table(table)),
            };
            Err(floor.into())
        }
    }
}

fn letters(show: &mlua::Table, key: &str) -> Result<[bool; 4], Error> {
    let text: mlua::LuaString = show.get(key)?;
    let text = text.to_string_lossy();
    let mut shown = [false; 4];
    for letter in text.chars() {
        match LETTERS.iter().position(|&known| known == letter) {
            Some(at) => shown[at] = true,
            None => {
                let show = ErrorKind::MonitorShow {
                    field: format!("tui.monitor.show.{key}"),
                    got: format!("{text:?}"),
                };
                return Err(show.into());
            }
        }
    }
    Ok(shown)
}
