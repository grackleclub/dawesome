//! One log event as a line to read.

use crossterm::style::{Color, Stylize};
use jiff::tz::TimeZone;

use crate::log::read::{self, Entry};

/// One event as the TUI's log pane and `synth log` on a terminal draw it.
pub struct Pretty<'a> {
    /// time of day, as [`clock`] or [`local`] gives it
    pub time: &'a str,
    /// as tracing names it: `ERROR`, `WARN`, `INFO`, `DEBUG`, `TRACE`
    pub level: &'a str,
    /// where it came from; `None` draws no column
    pub source: Option<Column<'a>>,
    pub message: &'a str,
    pub fields: Vec<(&'a str, &'a str)>,
}

/// The source column: synth's target, or an outside source, dimmed.
#[derive(Clone, Copy, Debug)]
pub struct Column<'a> {
    pub name: &'a str,
    /// padded to this many characters
    pub width: usize,
    pub outside: bool,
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
        let mut head = self.time.chars().count() + 7;
        if let Some(Column {
            name,
            width,
            outside,
        }) = self.source
        {
            pieces.push((
                format!(" {name:<width$}"),
                outside.then_some(Color::DarkGrey),
            ));
            head += width.max(name.chars().count()) + 1;
        }
        pieces.push((format!(" {}", self.message), None));
        let indent = format!("\n{}", " ".repeat(head));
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

/// `time`, µs since the epoch, as its time of day in `zone`, to the µs.
pub fn local(time: i64, zone: &TimeZone) -> String {
    match jiff::Timestamp::from_microsecond(time) {
        Ok(stamp) => stamp
            .to_zoned_datetime(zone.clone())
            .strftime("%H:%M:%S%.6f")
            .to_string(),
        Err(_) => read::timestamp(time),
    }
}

/// `entry` as `synth log` prints it on a terminal: its [`Entry::name`]
/// padded to `width`, its time in `zone`, and only synth's own fields, coloured.
pub fn line(entry: &Entry, width: usize, zone: &TimeZone) -> String {
    let time = local(entry.time, zone);
    let fields: Vec<(&str, String)> = match entry.source == read::SYNTH {
        true => entry
            .fields
            .iter()
            .map(|(key, value)| (key.as_str(), read::shown(value)))
            .collect(),
        false => Vec::new(),
    };
    let pretty = Pretty {
        time: &time,
        level: &entry.level,
        source: Some(Column {
            name: entry.name(),
            width,
            outside: entry.source != read::SYNTH,
        }),
        message: &entry.message,
        fields: fields.iter().map(|(k, v)| (*k, v.as_str())).collect(),
    };
    pretty
        .pieces(false)
        .into_iter()
        .map(|(text, ink)| match ink {
            // crossterm drops the escapes for NO_COLOR
            Some(ink) => text.with(ink).to_string(),
            None => text,
        })
        .collect()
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
