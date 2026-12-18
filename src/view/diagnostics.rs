//! Diagnostics as a person reads them on stderr.

use crate::diagnostic::Diagnostic;

mod draw;
mod group;

pub use crate::diagnostic::{call, column};
pub use draw::{color, count, draw};
pub use group::{fold_help, groups, noun, Group};

/// Holds that own the terminal now, as the TUI and an editor do, and what
/// arrived under them, drawn when the last ends. One lock for both, so a
/// hold cannot end between an emit's look and its wait.
#[derive(Default)]
struct Waiting {
    holds: usize,
    pending: Vec<Diagnostic>,
}

static WAITING: std::sync::Mutex<Waiting> = std::sync::Mutex::new(Waiting {
    holds: 0,
    pending: Vec::new(),
});

fn lock(waiting: &std::sync::Mutex<Waiting>) -> std::sync::MutexGuard<'_, Waiting> {
    waiting
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Keeps `diagnostics` when a hold is on, and says whether it did.
fn kept(waiting: &std::sync::Mutex<Waiting>, diagnostics: &[Diagnostic]) -> bool {
    let mut waiting = lock(waiting);
    if waiting.holds == 0 {
        return false;
    }
    waiting.pending.extend(diagnostics.iter().cloned());
    true
}

/// Ends one hold: what waited, when it was the last.
fn released(waiting: &std::sync::Mutex<Waiting>) -> Vec<Diagnostic> {
    let mut waiting = lock(waiting);
    waiting.holds = waiting.holds.saturating_sub(1);
    match waiting.holds {
        0 => std::mem::take(&mut waiting.pending),
        _ => Vec::new(),
    }
}

/// While the TUI or an editor owns the terminal: diagnostics wait, then
/// draw when the last hold drops.
pub struct Hold(());

/// A hold on drawing, for as long as it lives.
pub fn hold() -> Hold {
    lock(&WAITING).holds += 1;
    Hold(())
}

impl Drop for Hold {
    fn drop(&mut self) {
        emit(&released(&WAITING));
    }
}

/// Draws `diagnostics` on stderr: the one place a diagnostic reaches it.
/// Under a hold, they wait for it to end.
#[allow(clippy::print_stderr)]
pub fn emit(diagnostics: &[Diagnostic]) {
    if diagnostics.is_empty() || kept(&WAITING, diagnostics) {
        return;
    }
    eprint!("{}", draw(diagnostics, color()));
}

#[cfg(test)]
mod tests;
