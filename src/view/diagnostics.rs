//! Diagnostics as a person reads them on stderr.

use crate::diagnostic::Diagnostic;

mod draw;
mod group;

pub use crate::diagnostic::{call, column};
pub use draw::{color, count, draw, draw_in};
pub use group::{fold_help, groups, noun, Group};

/// Holds that own the terminal now, as the TUI and an editor do.
static HOLDS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// What arrived while a hold owned the terminal, drawn when it ends.
static PENDING: std::sync::Mutex<Vec<Diagnostic>> = std::sync::Mutex::new(Vec::new());

/// While the TUI or an editor owns the terminal: diagnostics wait, then
/// draw when the last hold drops.
pub struct Hold(());

/// A hold on drawing, for as long as it lives.
pub fn hold() -> Hold {
    HOLDS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    Hold(())
}

impl Drop for Hold {
    fn drop(&mut self) {
        if HOLDS.fetch_sub(1, std::sync::atomic::Ordering::SeqCst) == 1 {
            let waiting = std::mem::take(&mut *pending_lock());
            emit(&waiting);
        }
    }
}

fn pending_lock() -> std::sync::MutexGuard<'static, Vec<Diagnostic>> {
    PENDING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// How many diagnostics wait on a hold.
#[cfg(test)]
pub(crate) fn pending() -> usize {
    pending_lock().len()
}

/// Draws `diagnostics` on stderr: the one place a diagnostic reaches it.
/// Under a hold, they wait for it to end.
pub fn emit(diagnostics: &[Diagnostic]) {
    emit_in(diagnostics, 1);
}

/// As [`emit`], for diagnostics from `files` files.
#[allow(clippy::print_stderr)]
pub fn emit_in(diagnostics: &[Diagnostic], files: usize) {
    if diagnostics.is_empty() {
        return;
    }
    if HOLDS.load(std::sync::atomic::Ordering::SeqCst) > 0 {
        pending_lock().extend(diagnostics.iter().cloned());
        return;
    }
    eprint!("{}", draw_in(diagnostics, color(), files));
}

#[cfg(test)]
mod tests;
