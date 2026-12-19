//! Log events as stderr shows them with -v.

use std::fmt;

use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::{FmtContext, FormatEvent, FormatFields};
use tracing_subscriber::registry::LookupSpan;

use super::{painted, Piece, Pretty};
use crate::log::queue::Text;

/// Level, message, then `key=value` fields, coloured as the log pane and
/// `dawesome log` colour them, when the writer takes ANSI.
pub struct Notices;

impl<S, N> FormatEvent<S, N> for Notices
where
    S: tracing::Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        _: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &tracing::Event<'_>,
    ) -> fmt::Result {
        let color = writer.has_ansi_escapes();
        writeln!(writer, "{}", painted(pieces(event), color))
    }
}

/// `event` without time or source: a notice is now, and from the command.
fn pieces(event: &tracing::Event<'_>) -> Vec<Piece> {
    let text = Text::of(event);
    Pretty {
        time: None,
        level: event.metadata().level().as_str(),
        source: None,
        message: &text.message,
        fields: text
            .fields
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect(),
    }
    .pieces(false)
}

#[cfg(test)]
mod tests;
