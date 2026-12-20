//! Tracing events copied into a bounded queue for a view to drain each
//! frame. A full queue drops the event and counts it, so a thread that
//! logs never waits on the view.

use std::fmt::{self, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::Arc;

use tracing::field::{Field, Visit};
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::time::{FormatTime, SystemTime};
use tracing_subscriber::layer::Context;

use crate::spec::Severity;

/// One event as a view shows it: its level, message, fields, and when it
/// happened.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub severity: Severity,
    /// the subject: which part of dawesome spoke, as `output.audio`
    pub target: String,
    pub message: String,
    /// `key`, then the value as the JSON log writes it
    pub fields: Vec<(String, String)>,
    /// RFC 3339, from the JSON log's own timer, so the two read alike
    pub timestamp: String,
}

impl Event {
    /// The value of field `key`, as the JSON log writes it; a string
    /// without its quotes.
    pub fn field(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, value)| value.trim_matches('"'))
    }

    /// Whether the event is one that correlates with bad sound, marked by
    /// the field `alert = true`.
    pub fn alert(&self) -> bool {
        self.field("alert") == Some("true")
    }
}

/// How many warn and error events arrived, whether or not the queue had
/// room to show them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub warn: u64,
    pub error: u64,
}

/// The layer's end: forwards each event it is given.
pub struct Layer {
    tx: SyncSender<Event>,
    dropped: Arc<AtomicU64>,
    warns: Arc<AtomicU64>,
    errors: Arc<AtomicU64>,
}

/// The view's end: what the layer forwarded, how many it dropped, and
/// how many warns and errors it saw.
pub struct Queue {
    rx: Receiver<Event>,
    dropped: Arc<AtomicU64>,
    warns: Arc<AtomicU64>,
    errors: Arc<AtomicU64>,
}

/// A layer and the queue it fills, which holds `capacity` events.
pub fn queue(capacity: usize) -> (Layer, Queue) {
    let (tx, rx) = mpsc::sync_channel(capacity);
    let dropped = Arc::new(AtomicU64::new(0));
    let warns = Arc::new(AtomicU64::new(0));
    let errors = Arc::new(AtomicU64::new(0));
    (
        Layer {
            tx,
            dropped: Arc::clone(&dropped),
            warns: Arc::clone(&warns),
            errors: Arc::clone(&errors),
        },
        Queue {
            rx,
            dropped,
            warns,
            errors,
        },
    )
}

impl Queue {
    /// Every event waiting, oldest first.
    pub fn drain(&mut self) -> impl Iterator<Item = Event> + '_ {
        self.rx.try_iter()
    }

    /// Events lost to a full queue so far.
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// Warn and error events seen so far, counted before the queue, so a
    /// full one never undercounts.
    pub fn counts(&self) -> Counts {
        Counts {
            warn: self.warns.load(Ordering::Relaxed),
            error: self.errors.load(Ordering::Relaxed),
        }
    }
}

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Layer {
    fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
        let text = Text::of(event);
        let severity = severity(*event.metadata().level());
        match severity {
            Severity::Warn => self.warns.fetch_add(1, Ordering::Relaxed),
            Severity::Error => self.errors.fetch_add(1, Ordering::Relaxed),
            _ => 0,
        };
        let event = Event {
            severity,
            target: event.metadata().target().to_string(),
            message: text.message,
            fields: text.fields,
            timestamp: timestamp(),
        };
        // disconnected once the view has gone; nothing is left to show it
        if let Err(TrySendError::Full(_)) = self.tx.try_send(event) {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Now, RFC 3339, as the JSON log stamps an event.
pub fn timestamp() -> String {
    let mut timestamp = String::new();
    // writing to a String cannot fail
    let _ = SystemTime.format_time(&mut Writer::new(&mut timestamp));
    timestamp
}

/// trace is never shown, so it rides with debug.
fn severity(level: tracing::Level) -> Severity {
    match level {
        tracing::Level::ERROR => Severity::Error,
        tracing::Level::WARN => Severity::Warn,
        tracing::Level::INFO => Severity::Info,
        _ => Severity::Debug,
    }
}

/// An event's message and its other fields, each value as text.
#[derive(Default)]
pub(crate) struct Text {
    pub(crate) message: String,
    pub(crate) fields: Vec<(String, String)>,
}

impl Text {
    pub(crate) fn of(event: &tracing::Event<'_>) -> Self {
        let mut text = Text::default();
        event.record(&mut text);
        text
    }
}

impl Visit for Text {
    fn record_str(&mut self, field: &Field, value: &str) {
        match field.name() {
            "message" => self.message.push_str(value),
            name => self.fields.push((name.to_string(), value.to_string())),
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        match field.name() {
            "message" => {
                let _ = write!(self.message, "{value:?}");
            }
            name => self.fields.push((name.to_string(), format!("{value:?}"))),
        }
    }
}

#[cfg(test)]
mod tests;
