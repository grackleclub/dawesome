//! The build's identity, as `--version` prints it.

/// `Cargo.toml`'s version, or the release workflow's `DAWESOME_VERSION`.
/// An alpha sets it to its tag's version, as in `0.3.5-alpha.2+beef3d0`,
/// so the binary names the tag it ships under.
/// The name is a literal because `option_env!` accepts nothing else.
pub const VERSION: &str = match option_env!("DAWESOME_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};
