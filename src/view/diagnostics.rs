//! Diagnostics as a person reads them on stderr.

mod draw;
mod group;

pub use crate::diagnostic::{call, column};
pub use draw::{color, count, draw, draw_in};
pub use group::{fold_help, groups, noun, Group};

/// Draws `diagnostics` on stderr: the one place a diagnostic reaches it.
#[allow(clippy::print_stderr)]
pub fn emit(diagnostics: &[crate::diagnostic::Diagnostic]) {
    emit_in(diagnostics, 1);
}

/// As [`emit`], for diagnostics from `files` files.
#[allow(clippy::print_stderr)]
pub fn emit_in(diagnostics: &[crate::diagnostic::Diagnostic], files: usize) {
    if !diagnostics.is_empty() {
        eprint!("{}", draw_in(diagnostics, color(), files));
    }
}

#[cfg(test)]
mod tests;
