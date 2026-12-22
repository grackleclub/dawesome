//! The TUI's colours under `tui.colour`.

use std::str::FromStr;

use ratatui::style::Color;

use super::{field, Error, ErrorKind};

/// Only names: ratatui also reads indices and hex, which this setting does
/// not take.
pub(super) fn named(tui: &mlua::Table, key: &str) -> Result<Color, Error> {
    let colour: mlua::Table = tui.get(field::COLOUR)?;
    let text: mlua::LuaString = colour.get(key)?;
    let text = text.to_string_lossy();
    match Color::from_str(&text) {
        Ok(Color::Indexed(_) | Color::Rgb(..)) | Err(_) => {
            let unknown = ErrorKind::UnknownColour {
                field: format!("tui.colour.{key}"),
                got: format!("{text:?}"),
            };
            Err(unknown.into())
        }
        Ok(named) => Ok(named),
    }
}
