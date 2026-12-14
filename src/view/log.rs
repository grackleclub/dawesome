//! One JSON log event as a line to read.

use crossterm::style::{Color, Stylize};
use serde_json::Value;

use crate::spec::Severity;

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

    /// Columns the event takes on one line.
    fn width(&self) -> usize {
        let head = self.time.chars().count() + 7 + self.message.chars().count();
        let flat: usize = self.fields.iter().map(|(k, v)| k.len() + v.len() + 2).sum();
        head + flat
    }
}

/// `severity` as tracing names its level.
pub fn level(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "ERROR",
        Severity::Warn => "WARN",
        Severity::Info => "INFO",
        Severity::Debug => "DEBUG",
    }
}

/// `event`, a line of the JSON log, drawn as [`Pretty`]; the fields go
/// one per line when the event would run past `width`. Without `color`,
/// plain text. A span's close reads as its path, outermost first, with
/// `busy` and `idle` times. A line that is not an event passes through.
pub fn line(event: &str, color: bool, width: usize) -> String {
    let Ok(Value::Object(event)) = serde_json::from_str::<Value>(event) else {
        return event.to_string();
    };
    let text = |key: &str| event.get(key).and_then(Value::as_str).unwrap_or("");
    let empty = serde_json::Map::new();
    let fields = event
        .get("fields")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let mut message = fields.get("message").map(value).unwrap_or_default();
    let closed = span_path(&event);
    if let (Some(path), "close") = (&closed, message.as_str()) {
        message = path.clone();
    }
    let pairs: Vec<(&str, String)> = fields
        .iter()
        .filter(|(key, _)| *key != "message")
        .map(|(key, field)| {
            let key = match closed {
                Some(_) => key.strip_prefix("time.").unwrap_or(key),
                None => key,
            };
            (key, value(field))
        })
        .collect();
    let pretty = Pretty {
        time: clock(text("timestamp")),
        level: text("level"),
        message: &message,
        fields: pairs.iter().map(|(k, v)| (*k, v.as_str())).collect(),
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

/// `outer > inner` for the span an event is in, its parents first.
fn span_path(event: &serde_json::Map<String, Value>) -> Option<String> {
    let name = |span: &Value| span.get("name").and_then(Value::as_str).map(str::to_string);
    let current = name(event.get("span")?)?;
    let mut path: Vec<String> = event
        .get("spans")
        .and_then(Value::as_array)
        .map(|spans| spans.iter().filter_map(name).collect())
        .unwrap_or_default();
    // some formatters list the current span among its parents
    if path.last() != Some(&current) {
        path.push(current);
    }
    Some(path.join(" > "))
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

/// A string as it is, anything else as JSON.
fn value(field: &Value) -> String {
    match field {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// `event`, a line of the JSON log, as one `[[event]]` table, so every
/// line `synth log --toml` prints adds to one TOML document. A line that is
/// not an event, or holds a null TOML has no word for, is left out.
pub fn toml(event: &str) -> String {
    #[derive(serde::Serialize)]
    struct Events<'a> {
        event: [&'a Value; 1],
    }
    let Ok(event @ Value::Object(_)) = serde_json::from_str::<Value>(event) else {
        return String::new();
    };
    toml::to_string(&Events { event: [&event] })
        .map(|table| table + "\n")
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
