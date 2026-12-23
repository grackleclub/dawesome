// The logging feature testing itself: the one place a test emits events.
use std::sync::{Arc, Mutex};

use tracing_subscriber::layer::{Context, SubscriberExt};

use super::*;
use crate::view::log::{padded, Ink};

/// Each event's pieces, as the formatter draws them.
#[derive(Clone, Default)]
struct Drawn(Arc<Mutex<Vec<Vec<Piece>>>>);

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Drawn {
    fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
        self.0.lock().unwrap().push(pieces(event));
    }
}

fn drawn(emit: impl FnOnce()) -> Vec<Vec<Piece>> {
    let drawn = Drawn::default();
    crate::log::capture::under(tracing_subscriber::registry().with(drawn.clone()), emit);
    let pieces = drawn.0.lock().unwrap().clone();
    pieces
}

fn piece(text: &str, ink: Option<Ink>) -> Piece {
    (text.to_string(), ink)
}

#[test]
fn a_notice_is_level_message_then_dimmed_keys() {
    let drawn = drawn(|| tracing::info!(editor = "nvim", reason = "EDITOR", "opening"));
    let dim = Some(Ink::Dim);
    assert_eq!(
        drawn,
        [vec![
            piece(" INFO", Some(Ink::Info)),
            piece(&format!(" {}", padded("opening")), None),
            piece(" ", None),
            piece("editor=", dim),
            piece("nvim", None),
            piece(" ", None),
            piece("reason=", dim),
            piece("EDITOR", None),
        ]]
    );
}

#[test]
fn without_ansi_a_notice_is_its_pieces_uncoloured() {
    let drawn = drawn(|| tracing::warn!(frames = 512, "underrun"));
    let pieces = drawn[0].clone();
    let text: String = pieces.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(painted(pieces, false), text);
}
