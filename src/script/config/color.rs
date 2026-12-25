//! The TUI's colors, one per role: `tui.color` in settings.lua where it
//! sets the role, else the theme `tui.theme` picks, else the default
//! theme. Each is a name, an xterm-256 index, or `#rrggbb`.

use std::str::FromStr;

use ratatui::style::Color;

use super::{field, Error, ErrorKind, PathSegment};
use crate::spec::Colors;

/// Every role, by its path in a theme and under `tui.color`.
pub(super) const ROLES: &[&[&str]] = &[
    &["background"],
    &["mode", "navigate"],
    &["mode", "instrument"],
    &["shortcut"],
    &["monitor", "peak", "active"],
    &["monitor", "peak", "warn"],
    &["monitor", "peak", "clip"],
    &["monitor", "peak", "muted"],
    &["monitor", "peak", "floor"],
    &["monitor", "scope", "active"],
    &["monitor", "scope", "muted"],
    &["monitor", "scope", "grid"],
    &["monitor", "scope", "floor"],
    &["monitor", "spectrum", "active"],
    &["monitor", "spectrum", "muted"],
    &["monitor", "spectrum", "floor"],
    &["monitor", "tuner", "exact"],
    &["monitor", "tuner", "near"],
    &["monitor", "tuner", "off"],
    &["monitor", "tuner", "none"],
    &["monitor", "tuner", "grid"],
    &["graph", "inactive"],
    &["graph", "live"],
    &["fps", "ok"],
    &["fps", "bad"],
    &["meter", "ok"],
    &["meter", "warn"],
    &["meter", "danger"],
    &["meter", "inactive"],
    &["meter", "max"],
    &["log", "error"],
    &["log", "warn"],
    &["log", "info"],
    &["log", "debug"],
    &["log", "trace"],
    &["log", "inactive"],
    &["popup", "border"],
    &["popup", "background"],
    &["popup", "key"],
    &["popup", "text"],
    &["popup", "under"],
    &["keyboard", "white"],
    &["keyboard", "black"],
    &["keyboard", "background"],
    &["keyboard", "pressed"],
    &["keyboard", "above"],
    &["keyboard", "below"],
];

/// The stock theme every other falls back to.
const DEFAULT: &str = "default";

/// `tui` is the user's table, not yet complete: each key of `tui.color`
/// names a role or a group of them. Each color is checked once read.
pub(super) fn check(tui: &mlua::Table) -> Result<(), Error> {
    match tui.get::<Option<mlua::Table>>(field::COLOR)? {
        Some(color) => known(&color, &[]),
        None => Ok(()),
    }
}

fn known(table: &mlua::Table, prefix: &[String]) -> Result<(), Error> {
    let at = |path: &[String]| {
        let mut name = format!("settings.lua tui {}", field::COLOR);
        for key in path {
            name.push('.');
            name.push_str(key);
        }
        name
    };
    for pair in table.pairs::<mlua::Value, mlua::Value>() {
        let (key, value) = pair?;
        let key = key.to_string()?;
        let mut path = prefix.to_vec();
        path.push(key.clone());
        let role = ROLES
            .iter()
            .any(|role| starts(role, &path) && role.len() == path.len());
        let group = ROLES
            .iter()
            .any(|role| starts(role, &path) && role.len() > path.len());
        match value {
            _ if role => {}
            mlua::Value::Table(inner) if group => known(&inner, &path)?,
            value if group => {
                let kind = ErrorKind::WrongType {
                    expected: "a table",
                    got: value.type_name().to_string(),
                };
                return Err(Error::named(kind, &at(prefix), None).under(PathSegment::Field(key)));
            }
            _ => {
                let mut expected: Vec<&'static str> = ROLES
                    .iter()
                    .filter(|role| role.len() > prefix.len() && starts(role, prefix))
                    .map(|role| role[prefix.len()])
                    .collect();
                expected.dedup();
                let kind = ErrorKind::UnknownField {
                    field: key,
                    expected,
                };
                return Err(Error::named(kind, &at(prefix), None));
            }
        }
    }
    Ok(())
}

/// Whether `role` begins with `path`.
fn starts(role: &[&str], path: &[String]) -> bool {
    role.len() >= path.len() && role.iter().zip(path).all(|(a, b)| a == b)
}

/// Where a role's color came from, to name it when it does not read.
enum Origin<'a> {
    /// `tui.color` in settings.lua
    Setting,
    /// a theme from `theme/`, by its name
    Theme(&'a str),
    /// a theme written in settings.lua as a table
    Inline,
}

/// Every color, from a complete `tui`.
pub(super) fn colors(lua: &mlua::Lua, tui: &mlua::Table) -> Result<Colors, Error> {
    let over = tui.get::<Option<mlua::Table>>(field::COLOR)?;
    let theme: mlua::Table = tui.get(field::THEME)?;
    let name = theme_name(&theme)?;
    let default: mlua::Table = super::super::sandbox::chunk(
        lua,
        format!("return daw.{}.{DEFAULT}", field::THEME),
        "theme",
    )?
    .eval()?;
    // a home whose own default lacks a role still has the built-in one's
    let built_in = super::super::home::stock("theme/default.lua").ok_or(ErrorKind::MissingField)?;
    let stock: mlua::Table = lua
        .load(built_in)
        .set_name("theme/default.lua (built in)")
        .eval()?;
    let picked = match &name {
        Some(name) => Origin::Theme(name),
        None => Origin::Inline,
    };
    let mut sources = Vec::new();
    if let Some(over) = &over {
        sources.push((over, Origin::Setting));
    }
    sources.push((&theme, picked));
    sources.push((&default, Origin::Theme(DEFAULT)));
    sources.push((&stock, Origin::Theme(DEFAULT)));
    let role = |path: &[&str]| -> Result<Option<Color>, Error> {
        for (table, origin) in &sources {
            let value = lookup(table, path)?;
            if !value.is_nil() {
                return read(&value, path, origin).map(Some);
            }
        }
        Ok(None)
    };
    let need = |path: &[&str]| -> Result<Color, Error> {
        role(path)?.ok_or_else(|| {
            path.iter().fold(
                Error::named(ErrorKind::MissingField, field::THEME, None),
                |error, key| error.under(PathSegment::Field((*key).to_string())),
            )
        })
    };
    Ok(Colors {
        background: role(&["background"])?,
        navigate: need(&["mode", "navigate"])?,
        instrument: need(&["mode", "instrument"])?,
        shortcut: need(&["shortcut"])?,
        peak_active: need(&["monitor", "peak", "active"])?,
        peak_warn: need(&["monitor", "peak", "warn"])?,
        peak_clip: need(&["monitor", "peak", "clip"])?,
        peak_muted: need(&["monitor", "peak", "muted"])?,
        peak_floor: need(&["monitor", "peak", "floor"])?,
        scope_active: need(&["monitor", "scope", "active"])?,
        scope_muted: need(&["monitor", "scope", "muted"])?,
        scope_grid: need(&["monitor", "scope", "grid"])?,
        scope_floor: need(&["monitor", "scope", "floor"])?,
        spectrum_active: need(&["monitor", "spectrum", "active"])?,
        spectrum_muted: need(&["monitor", "spectrum", "muted"])?,
        spectrum_floor: need(&["monitor", "spectrum", "floor"])?,
        tuner_exact: need(&["monitor", "tuner", "exact"])?,
        tuner_near: need(&["monitor", "tuner", "near"])?,
        tuner_off: need(&["monitor", "tuner", "off"])?,
        tuner_none: need(&["monitor", "tuner", "none"])?,
        tuner_grid: need(&["monitor", "tuner", "grid"])?,
        graph_inactive: need(&["graph", "inactive"])?,
        graph_live: need(&["graph", "live"])?,
        fps_ok: need(&["fps", "ok"])?,
        fps_bad: need(&["fps", "bad"])?,
        meter_ok: need(&["meter", "ok"])?,
        meter_warn: need(&["meter", "warn"])?,
        meter_danger: need(&["meter", "danger"])?,
        meter_inactive: need(&["meter", "inactive"])?,
        meter_max: need(&["meter", "max"])?,
        log_error: need(&["log", "error"])?,
        log_warn: need(&["log", "warn"])?,
        log_info: need(&["log", "info"])?,
        log_debug: need(&["log", "debug"])?,
        log_trace: need(&["log", "trace"])?,
        log_inactive: need(&["log", "inactive"])?,
        popup_border: need(&["popup", "border"])?,
        popup_background: need(&["popup", "background"])?,
        popup_key: need(&["popup", "key"])?,
        popup_text: need(&["popup", "text"])?,
        popup_under: need(&["popup", "under"])?,
        key_white: need(&["keyboard", "white"])?,
        key_black: need(&["keyboard", "black"])?,
        key_background: need(&["keyboard", "background"])?,
        key_pressed: need(&["keyboard", "pressed"])?,
        key_above: need(&["keyboard", "above"])?,
        key_below: need(&["keyboard", "below"])?,
    })
}

/// The name `daw.theme.<name>` gave `theme`, if it came from there.
fn theme_name(theme: &mlua::Table) -> mlua::Result<Option<String>> {
    match theme.metatable() {
        Some(meta) => meta.get(field::THEME),
        None => Ok(None),
    }
}

/// The value at `path` in `table`; nil where a group is not a table.
pub(super) fn lookup(table: &mlua::Table, path: &[&str]) -> mlua::Result<mlua::Value> {
    let mut value = mlua::Value::Table(table.clone());
    for key in path {
        value = match value {
            mlua::Value::Table(inner) => inner.get(*key)?,
            _ => return Ok(mlua::Value::Nil),
        };
    }
    Ok(value)
}

/// `value`, the role at `path`, as a color, or an error naming where it
/// came from.
fn read(value: &mlua::Value, path: &[&str], origin: &Origin) -> Result<Color, Error> {
    let color = match value {
        mlua::Value::Integer(index) => u8::try_from(*index).ok().map(Color::Indexed),
        mlua::Value::Number(index) if index.fract() == 0.0 && (0.0..=255.0).contains(index) => {
            Some(Color::Indexed(*index as u8))
        }
        mlua::Value::String(text) => parsed(&text.to_string_lossy()),
        _ => None,
    };
    color.ok_or_else(|| {
        let got = match value {
            mlua::Value::String(text) => format!("{:?}", text.to_string_lossy()),
            mlua::Value::Integer(index) => index.to_string(),
            mlua::Value::Number(index) => index.to_string(),
            mlua::Value::Table(_) => "a table".to_string(),
            other => other.type_name().to_string(),
        };
        let key = path.join(".");
        match origin {
            Origin::Setting => ErrorKind::UnknownColor {
                field: format!("tui.{}.{key}", field::COLOR),
                got,
            },
            Origin::Inline => ErrorKind::UnknownColor {
                field: format!("tui.{}.{key}", field::THEME),
                got,
            },
            Origin::Theme(theme) => ErrorKind::ThemeColor {
                theme: (*theme).to_string(),
                key,
                got,
            },
        }
        .into()
    })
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
