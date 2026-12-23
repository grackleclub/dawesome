//! The TUI's colors, each under its own `tui.*.color`: a name, an xterm-256
//! index, `#rrggbb`, or a color of a theme's palette.

use std::str::FromStr;

use ratatui::style::Color;

use super::{field, Error, ErrorKind};
use crate::script::schema::{self, Schema};
use crate::spec::Colors;

/// A group of colors: the path under `tui` to the table holding `color`,
/// that table's schema when no other check covers it, and the schema of
/// `color` itself.
struct Group {
    path: &'static [&'static str],
    holder: Option<&'static Schema>,
    colors: &'static Schema,
}

const GROUPS: [Group; 8] = [
    Group {
        path: &[field::MODE],
        holder: Some(&schema::CONFIG_MODE),
        colors: &schema::CONFIG_MODE_COLOR,
    },
    Group {
        path: &[field::GRAPH],
        holder: Some(&schema::CONFIG_GRAPH),
        colors: &schema::CONFIG_GRAPH_COLOR,
    },
    Group {
        path: &[field::METER],
        holder: Some(&schema::CONFIG_METER),
        colors: &schema::CONFIG_METER_COLOR,
    },
    Group {
        path: &[field::POPUP],
        holder: Some(&schema::CONFIG_POPUP),
        colors: &schema::CONFIG_POPUP_COLOR,
    },
    // `tui.log` is checked with its other settings
    Group {
        path: &[field::LOG],
        holder: None,
        colors: &schema::CONFIG_LOG_COLOR,
    },
    Group {
        path: &[field::MONITOR, field::GAIN],
        holder: Some(&schema::CONFIG_GAIN),
        colors: &schema::CONFIG_GAIN_COLOR,
    },
    Group {
        path: &[field::MONITOR, field::SCOPE],
        holder: Some(&schema::CONFIG_MONITOR_SCOPE),
        colors: &schema::CONFIG_SCOPE_COLOR,
    },
    Group {
        path: &[field::MONITOR, field::SPECTRUM],
        holder: Some(&schema::CONFIG_MONITOR_SPECTRUM),
        colors: &schema::CONFIG_SPECTRUM_COLOR,
    },
];

/// The table at `path` under `tui`, if there is one.
fn at(tui: &mlua::Table, path: &[&str]) -> mlua::Result<Option<mlua::Table>> {
    let mut table = tui.clone();
    for key in path {
        match table.get::<Option<mlua::Table>>(*key)? {
            Some(inner) => table = inner,
            None => return Ok(None),
        }
    }
    Ok(Some(table))
}

/// `tui` is the user's table, not yet complete.
pub(super) fn check(tui: &mlua::Table) -> Result<(), Error> {
    if let Some(color) = tui.get::<Option<mlua::Table>>(field::COLOR)? {
        schema::CONFIG_TUI_COLOR.check(&color, None)?;
    }
    if let Some(shortcut) = tui.get::<Option<mlua::Table>>(field::SHORTCUT)? {
        schema::CONFIG_SHORTCUT.check(&shortcut, None)?;
    }
    for group in &GROUPS {
        let Some(holder) = at(tui, group.path)? else {
            continue;
        };
        if let Some(schema) = group.holder {
            schema.check(&holder, None)?;
        }
        if let Some(colors) = holder.get::<Option<mlua::Table>>(field::COLOR)? {
            group.colors.check(&colors, None)?;
        }
    }
    Ok(())
}

/// Every color, from a complete `tui`.
pub(super) fn colors(tui: &mlua::Table) -> Result<Colors, Error> {
    let group = |path: &[&str]| -> Result<(mlua::Table, String), Error> {
        let holder = at(tui, path)?.ok_or(ErrorKind::MissingField)?;
        let colors: mlua::Table = holder.get(field::COLOR)?;
        Ok((colors, format!("tui.{}.color", path.join("."))))
    };
    let (mode, mode_at) = group(&[field::MODE])?;
    let (gain, gain_at) = group(&[field::MONITOR, field::GAIN])?;
    let (scope, scope_at) = group(&[field::MONITOR, field::SCOPE])?;
    let (spectrum, spectrum_at) = group(&[field::MONITOR, field::SPECTRUM])?;
    let (graph, graph_at) = group(&[field::GRAPH])?;
    let (meter, meter_at) = group(&[field::METER])?;
    let (log, log_at) = group(&[field::LOG])?;
    let (popup, popup_at) = group(&[field::POPUP])?;
    let shortcut: mlua::Table = tui.get(field::SHORTCUT)?;
    let whole: mlua::Table = tui.get(field::COLOR)?;
    let background = match whole.get::<mlua::Value>(field::BACKGROUND)? {
        mlua::Value::Nil => None,
        _ => Some(read(&whole, field::BACKGROUND, "tui.color")?),
    };
    Ok(Colors {
        background,
        navigate: read(&mode, field::NAVIGATE, &mode_at)?,
        instrument: read(&mode, field::INSTRUMENT, &mode_at)?,
        shortcut: read(&shortcut, field::COLOR, "tui.shortcut")?,
        gain_active: read(&gain, field::ACTIVE, &gain_at)?,
        gain_warn: read(&gain, field::WARN, &gain_at)?,
        gain_clip: read(&gain, field::CLIP, &gain_at)?,
        gain_muted: read(&gain, field::MUTED, &gain_at)?,
        gain_floor: read(&gain, field::FLOOR, &gain_at)?,
        scope_active: read(&scope, field::ACTIVE, &scope_at)?,
        scope_muted: read(&scope, field::MUTED, &scope_at)?,
        scope_grid: read(&scope, field::GRID, &scope_at)?,
        spectrum_active: read(&spectrum, field::ACTIVE, &spectrum_at)?,
        spectrum_muted: read(&spectrum, field::MUTED, &spectrum_at)?,
        graph_inactive: read(&graph, field::INACTIVE, &graph_at)?,
        meter_ok: read(&meter, field::OK, &meter_at)?,
        meter_warn: read(&meter, field::WARN, &meter_at)?,
        meter_danger: read(&meter, field::DANGER, &meter_at)?,
        meter_inactive: read(&meter, field::INACTIVE, &meter_at)?,
        meter_max: read(&meter, field::MAX, &meter_at)?,
        log_error: read(&log, field::ERROR, &log_at)?,
        log_warn: read(&log, field::WARN, &log_at)?,
        log_info: read(&log, field::INFO, &log_at)?,
        log_debug: read(&log, field::DEBUG, &log_at)?,
        log_trace: read(&log, field::TRACE, &log_at)?,
        log_inactive: read(&log, field::INACTIVE, &log_at)?,
        popup_border: read(&popup, field::BORDER, &popup_at)?,
        popup_background: read(&popup, field::BACKGROUND, &popup_at)?,
        popup_key: read(&popup, field::KEY, &popup_at)?,
        popup_text: read(&popup, field::TEXT, &popup_at)?,
        popup_shadow: read(&popup, field::SHADOW, &popup_at)?,
        popup_under: read(&popup, field::UNDER, &popup_at)?,
    })
}

/// The color at `key` in `table`, the group at `path`. A palette's color
/// is kept in its metatable; an index is already bounded by the schema.
fn read(table: &mlua::Table, key: &str, path: &str) -> Result<Color, Error> {
    let unknown = |got: String| -> Error {
        ErrorKind::UnknownColor {
            field: format!("{path}.{key}"),
            got,
        }
        .into()
    };
    let value = match table.get::<mlua::Value>(key)? {
        mlua::Value::Table(palette) => match palette.metatable() {
            Some(meta) => meta.get::<mlua::Value>(field::COLOR)?,
            None => return Err(unknown("a table".to_string())),
        },
        value => value,
    };
    match value {
        mlua::Value::Integer(index) => u8::try_from(index)
            .map(Color::Indexed)
            .map_err(|_| unknown(index.to_string())),
        mlua::Value::Number(index) if index.fract() == 0.0 && (0.0..=255.0).contains(&index) => {
            Ok(Color::Indexed(index as u8))
        }
        mlua::Value::String(text) => {
            let text = text.to_string_lossy();
            parsed(&text).ok_or_else(|| unknown(format!("{text:?}")))
        }
        mlua::Value::Number(index) => Err(unknown(index.to_string())),
        _ => Err(unknown("neither a string nor a number".to_string())),
    }
}

/// A name or `#rrggbb`. ratatui reads a bare number as an index too, which
/// a string here may not be: an index is written as a number.
pub(super) fn parsed(text: &str) -> Option<Color> {
    if let Some(hex) = text.strip_prefix('#') {
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
        return Some(Color::Rgb(byte(0)?, byte(2)?, byte(4)?));
    }
    match Color::from_str(text) {
        Ok(Color::Indexed(_) | Color::Rgb(..)) | Err(_) => None,
        Ok(named) => Some(named),
    }
}
