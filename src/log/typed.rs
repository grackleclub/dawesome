//! Typed log events: each subject's events are an enum, and its [`Log`]
//! impl is the one place a value becomes a target, level, message, and
//! fields. Tests compare the values [`captured`] keeps, never the text.

use std::any::Any;
use std::cell::RefCell;

/// A value that logs itself.
pub trait Log: Clone + std::fmt::Debug + Send + 'static {
    /// One tracing event: this value's target, level, message, and fields.
    fn log(&self);
}

thread_local! {
    static KEPT: RefCell<Option<Vec<Box<dyn Any + Send>>>> = const { RefCell::new(None) };
}

/// Logs `event`, keeping a copy while [`captured`] runs on this thread.
pub fn emit<E: Log>(event: E) {
    KEPT.with(|kept| {
        if let Some(kept) = kept.borrow_mut().as_mut() {
            kept.push(Box::new(event.clone()));
        }
    });
    event.log();
}

/// Each `E` that `run` emits on this thread, in order.
#[doc(hidden)]
pub fn captured<E: Log>(run: impl FnOnce()) -> Vec<E> {
    let outer = KEPT.with(|kept| kept.borrow_mut().replace(Vec::new()));
    run();
    let mine = KEPT.with(|kept| std::mem::replace(&mut *kept.borrow_mut(), outer));
    let mine = mine.unwrap_or_default();
    let found = mine
        .iter()
        .filter_map(|event| event.downcast_ref::<E>().cloned())
        .collect();
    // a capture inside another leaves the outer one whole
    KEPT.with(|kept| {
        if let Some(outer) = kept.borrow_mut().as_mut() {
            outer.extend(mine);
        }
    });
    found
}

/// Each tracing event `run` raises on this thread, as the TUI's pane
/// gets it: for tests of a [`Log`] impl's target, level, and fields.
#[doc(hidden)]
pub fn traced(run: impl FnOnce()) -> Vec<super::queue::Event> {
    use tracing_subscriber::layer::SubscriberExt;
    let (layer, mut queue) = super::queue::queue(65_536);
    tracing::subscriber::with_default(tracing_subscriber::registry().with(layer), run);
    queue.drain().collect()
}
