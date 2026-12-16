//! Typed log events: each subject's events are an enum. Its [`Log::level`]
//! is plain data, which tests compare; its [`Log::emit`] is the only place
//! a value becomes a tracing event, with its target, message, and fields.

use std::any::Any;
use std::cell::RefCell;

/// A value that logs itself.
pub trait Log: Clone + std::fmt::Debug + Send + 'static {
    fn level(&self) -> tracing::Level;
    /// One tracing event at [`Log::level`]: the target, message, and
    /// fields this value reads as.
    fn emit(&self);
}

/// A tracing event at a level known only at run time; tracing's macros
/// need it constant.
macro_rules! at {
    ($level:expr, $($rest:tt)+) => {
        match $level {
            tracing::Level::ERROR => tracing::error!($($rest)+),
            tracing::Level::WARN => tracing::warn!($($rest)+),
            tracing::Level::INFO => tracing::info!($($rest)+),
            tracing::Level::DEBUG => tracing::debug!($($rest)+),
            _ => tracing::trace!($($rest)+),
        }
    };
}
pub(crate) use at;

thread_local! {
    static KEPT: RefCell<Option<Vec<Box<dyn Any + Send>>>> = const { RefCell::new(None) };
}

/// Emits `event`, keeping the value itself while [`captured`] runs on
/// this thread.
pub fn emit<E: Log>(event: E) {
    KEPT.with(|kept| {
        if let Some(kept) = kept.borrow_mut().as_mut() {
            kept.push(Box::new(event.clone()));
        }
    });
    event.emit();
}

/// Each `E` value that `run` emits on this thread, in order; the values,
/// never what tracing makes of them.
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
