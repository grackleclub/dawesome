//! Diagnostics as a person reads them on stderr.

mod draw;
mod group;

pub use crate::diagnostic::{call, column};
pub use draw::{color, count, draw};
pub use group::{fold_help, groups, noun, Group};

/// Draws `diagnostics` on stderr: the one place a diagnostic reaches it.
#[allow(clippy::print_stderr)]
pub fn emit(diagnostics: &[crate::diagnostic::Diagnostic]) {
    if !diagnostics.is_empty() {
        eprint!("{}", draw(diagnostics, color()));
    }
}

#[cfg(test)]
mod tests;
