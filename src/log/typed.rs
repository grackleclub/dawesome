//! Typed log events: each subject's events are an enum. Its [`Log::level`]
//! is plain data, which tests compare; its [`Log::emit`] is the only place
//! a value becomes a tracing event, with its target, message, and fields.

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

/// Where a long-running piece of work hands each event as it happens,
/// so events before a failure still log.
pub type Sink<E> = Box<dyn FnMut(E) + Send>;

pub fn emit<E: Log>(event: E) {
    event.emit();
}
