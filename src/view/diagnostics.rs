//! Diagnostics as a person reads them on stderr.

mod draw;
mod group;

pub use draw::{color, count, draw};
pub use group::{column, fold_help, groups, Group};

#[cfg(test)]
mod tests;
