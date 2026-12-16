//! One log entry as a line to read.

use crossterm::style::{Color, Stylize};

use crate::log::read::{self, Entry};

/// Where fields wrap when the terminal's width is unknown.
pub const WIDTH: usize = 80;

/// The terminal's width, or [`WIDTH`] without one.
pub fn width() -> usize {
    crossterm::terminal::size().map_or(WIDTH, |(cols, _)| usize::from(cols))
}

/// One event as `synth log` and the TUI's log pane both draw it.
pub struct Pretty<'a> {
    /// as [`clock`] reads it
    pub time: &'a str,
    /// as tracing names it: `ERROR`, `WARN`, `INFO`, `DEBUG`, `TRACE`
    pub level: &'a str,
    /// where it came from, as `synth` or `pipewire`; the pane has one
    pub source: Option<&'a str>,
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
        ];
        if let Some(source) = self.source {
            pieces.push((format!(" {source}"), dim));
        }
        pieces.push((format!(" {}", self.message), None));
        let indent = format!("\n{}", " ".repeat(self.head()));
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

    /// Columns before the message.
    fn head(&self) -> usize {
        let source = self.source.map_or(0, |source| source.chars().count() + 1);
        self.time.chars().count() + 7 + source
    }

    /// Columns the event takes on one line.
    fn width(&self) -> usize {
        let head = self.head() + self.message.chars().count();
        let flat: usize = self.fields.iter().map(|(k, v)| k.len() + v.len() + 2).sum();
        head + flat
    }
}

/// `entry` drawn as [`Pretty`]; the fields go one per line when it would
/// run past `width`. Without `color`, plain text.
pub fn line(entry: &Entry, color: bool, width: usize) -> String {
    let stamp = read::timestamp(entry.time);
    let fields: Vec<(&str, String)> = entry
        .fields
        .iter()
        .map(|(key, value)| (key.as_str(), read::shown(value)))
        .collect();
    let pretty = Pretty {
        time: clock(&stamp),
        level: &entry.level,
        source: Some(&entry.source),
        message: &entry.message,
        fields: fields.iter().map(|(k, v)| (*k, v.as_str())).collect(),
    };
    pretty
        .pieces(pretty.width() > width)
        .into_iter()
        .map(|(text, ink)| match (color, ink) {
            (true, Some(ink)) => text.with(ink).to_string(),
            _ => text,
        })
        .collect()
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
mod tests;
