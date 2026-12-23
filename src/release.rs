//! The build's identity, as `--version` prints it.

/// `Cargo.toml`'s version, or the release workflow's `DAWESOME_VERSION`.
/// A dev build sets the full tag version, so the binary names its own tag.
/// The name is a literal because `option_env!` accepts nothing else.
pub const VERSION: &str = match option_env!("DAWESOME_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};
