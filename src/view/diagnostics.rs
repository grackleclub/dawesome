//! Diagnostics as a person reads them on stderr.

mod group;

pub use group::{column, fold_help, groups, Group};

#[cfg(test)]
mod tests;
