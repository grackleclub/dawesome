//! Diagnostics as a person reads them on stderr.

use crate::diagnostic::Diagnostic;

mod draw;
mod group;

pub use crate::diagnostic::{call, column};
pub use draw::{color, count, draw, draw_in};
pub use group::{fold_help, groups, noun, Group};

/// Holds that own the terminal now, as the TUI and an editor do, and what
/// arrived under them, drawn when the last ends. One lock for both, held
/// while drawing, so a hold cannot start or end mid-draw.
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
fn kept(waiting: &mut Waiting, diagnostics: &[Diagnostic]) -> bool {
    if waiting.holds == 0 {
        return false;
    }
    waiting.pending.extend(diagnostics.iter().cloned());
    true
}

/// Ends one hold: what waited, when it was the last.
fn released(waiting: &mut Waiting) -> Vec<Diagnostic> {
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
        let mut waiting = lock(&WAITING);
        let released = released(&mut waiting);
        print(&released, 1);
    }
}

/// Draws `diagnostics` on stderr: the one place a diagnostic reaches it.
/// Under a hold, they wait for it to end.
pub fn emit(diagnostics: &[Diagnostic]) {
    emit_in(diagnostics, 1);
}

/// As [`emit`], for diagnostics from `files` files.
pub fn emit_in(diagnostics: &[Diagnostic], files: usize) {
    let mut waiting = lock(&WAITING);
    if !kept(&mut waiting, diagnostics) {
        print(diagnostics, files);
    }
}

/// Draws `diagnostics` on stderr; callers hold the lock on [`WAITING`].
#[allow(clippy::print_stderr)]
fn print(diagnostics: &[Diagnostic], files: usize) {
    if !diagnostics.is_empty() {
        eprint!("{}", draw_in(diagnostics, color(), files));
    }
}

#[cfg(test)]
mod tests;
