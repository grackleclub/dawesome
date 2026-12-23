//! One log event as a line to read.

use crossterm::style::{Color, Stylize};
use jiff::tz::TimeZone;

use crate::log::read::{self, Entry};

pub mod stderr;

/// One event as the TUI's log pane, `dawesome log` on a terminal, and a CLI
/// notice on stderr draw it.
pub struct Pretty<'a> {
    /// time of day, as [`clock`] or [`local`] gives it; `None` draws none
    pub time: Option<&'a str>,
    /// as tracing names it: `ERROR`, `WARN`, `INFO`, `DEBUG`, `TRACE`
    pub level: &'a str,
    /// where it came from; `None` draws no column
    pub source: Option<Column<'a>>,
    pub message: &'a str,
    pub fields: Vec<(&'a str, &'a str)>,
}

/// The least width of the source column, and of a message that fields
/// follow; a longer one prints in full and pushes only its own line.
pub const COLUMN: usize = 16;

/// The source column: dawesome's target, or an outside source, dimmed.
#[derive(Clone, Copy, Debug)]
pub struct Column<'a> {
    pub name: &'a str,
    pub outside: bool,
}

/// `text` padded with spaces to [`COLUMN`], never cut.
pub fn padded(text: &str) -> String {
    format!("{text:<COLUMN$}")
}

/// What a piece of a drawn event is, which its drawer colours: stderr in
/// fixed colours, the TUI in its settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    /// time, keys, and an outside source
    Dim,
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

impl Ink {
    /// The level named as tracing names it: `ERROR`, `WARN`, and so on.
    pub fn level(level: &str) -> Self {
        match level {
            "ERROR" => Self::Error,
            "WARN" => Self::Warn,
            "INFO" => Self::Info,
            "DEBUG" => Self::Debug,
            _ => Self::Trace,
        }
    }

    /// As stderr and `dawesome log` draw it.
    fn colour(self) -> Color {
        match self {
            Self::Dim => Color::DarkGrey,
            Self::Error => Color::Red,
            Self::Warn => Color::Yellow,
            Self::Info => Color::Green,
            Self::Debug => Color::Blue,
            Self::Trace => Color::Magenta,
        }
    }
}

/// A piece of a drawn event, and its ink; `None` is the terminal's own.
pub type Piece = (String, Option<Ink>);

impl Pretty<'_> {
    /// Time, level, message, then `key=value` fields, each after a space,
    /// or with `wrap` on its own line, indented under the message. The
    /// level is coloured, and time and keys are dimmed.
    pub fn pieces(&self, wrap: bool) -> Vec<Piece> {
        let dim = Some(Ink::Dim);
        let mut pieces = Vec::new();
        let mut head = 6;
        if let Some(time) = self.time {
            pieces.push((time.to_string(), dim));
            pieces.push((" ".to_string(), None));
            head += time.chars().count() + 1;
        }
        pieces.push((format!("{:>5}", self.level), Some(Ink::level(self.level))));
        if let Some(Column { name, outside }) = self.source {
            let name = padded(name);
            head += name.chars().count() + 1;
            pieces.push((format!(" {name}"), outside.then_some(Ink::Dim)));
        }
        let message = match self.fields.is_empty() || wrap {
            true => self.message.to_string(),
            false => padded(self.message),
        };
        pieces.push((format!(" {message}"), None));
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

/// `entry` as `dawesome log` prints it on a terminal: its [`Entry::name`]
/// padded to [`COLUMN`], its time in `zone`, and only dawesome's own fields,
/// coloured.
pub fn line(entry: &Entry, zone: &TimeZone) -> String {
    let time = local(entry.time, zone);
    let fields: Vec<(&str, String)> = match entry.source == read::DAWESOME {
        true => entry
            .fields
            .iter()
            .map(|(key, value)| (key.as_str(), read::shown(value)))
            .collect(),
        false => Vec::new(),
    };
    let pretty = Pretty {
        time: Some(&time),
        level: &entry.level,
        source: Some(Column {
            name: entry.name(),
            outside: entry.source != read::DAWESOME,
        }),
        message: &entry.message,
        fields: fields.iter().map(|(k, v)| (*k, v.as_str())).collect(),
    };
    painted(pretty.pieces(false), true)
}

/// `pieces` as one string, with `color` in their colours.
pub fn painted(pieces: Vec<Piece>, color: bool) -> String {
    pieces
        .into_iter()
        .map(|(text, ink)| match ink.filter(|_| color) {
            // crossterm drops the escapes for NO_COLOR
            Some(ink) => text.with(ink.colour()).to_string(),
            None => text,
        })
        .collect()
}

/// `entry` as one `[[event]]` table, so every entry `dawesome log --toml`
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
