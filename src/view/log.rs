//! One log event as a line to read.

use crossterm::style::Color;

use crate::log::read::Entry;

/// One event as the TUI's log pane draws it.
pub struct Pretty<'a> {
    /// as [`clock`] reads it
    pub time: &'a str,
    /// as tracing names it: `ERROR`, `WARN`, `INFO`, `DEBUG`, `TRACE`
    pub level: &'a str,
    pub message: &'a str,
    pub fields: Vec<(&'a str, &'a str)>,
}

/// A piece of a drawn event, and its colour; `None` is the terminal's own.
pub type Piece = (String, Option<Color>);

impl Pretty<'_> {
    /// Time, level, message, then `key=value` fields, each after a space,
    /// or with `wrap` on its own line, indented under the message. The
    /// level is coloured, and time and keys are dimmed.
    pub fn pieces(&self, wrap: bool) -> Vec<Piece> {
        let dim = Some(Color::DarkGrey);
        let mut pieces = vec![
            (self.time.to_string(), dim),
            (" ".to_string(), None),
            (format!("{:>5}", self.level), Some(level_color(self.level))),
            (format!(" {}", self.message), None),
        ];
        let indent = format!("\n{}", " ".repeat(self.time.chars().count() + 7));
        for &(key, field) in &self.fields {
            let gap = if wrap {
                indent.clone()
            } else {
                " ".to_string()
            };
            pieces.push((gap, None));
            pieces.push((format!("{key}="), dim));
            pieces.push((field.to_string(), None));
        }
        pieces
    }
}

/// `timestamp`, RFC 3339 as the JSON log writes it, as its time of day to
/// the millisecond.
pub fn clock(timestamp: &str) -> &str {
    // the date is the file's, and a session rarely spans one
    let time = timestamp
        .split_once('T')
        .map_or(timestamp, |(_, time)| time);
    time.get(..12).unwrap_or(time)
}

fn level_color(level: &str) -> Color {
    match level {
        "ERROR" => Color::Red,
        "WARN" => Color::Yellow,
        "INFO" => Color::Green,
        "DEBUG" => Color::Blue,
        _ => Color::Magenta,
    }
}

/// `entry` as one `[[event]]` table, so every entry `synth log --toml`
/// prints adds to one TOML document. One holding a null, which TOML has
/// no word for, is left out.
pub fn toml(entry: &Entry) -> String {
    #[derive(serde::Serialize)]
    struct Events<'a> {
        event: [&'a Entry; 1],
    }
    toml::to_string(&Events { event: [entry] })
        .map(|table| table + "\n")
        .unwrap_or_default()
}

#[cfg(test)]
pub(crate) mod tests;
