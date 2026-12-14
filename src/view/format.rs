//! A command's result on stdout: the human format, JSON, or TOML.

use std::io::{IsTerminal, Write};

use serde::Serialize;

/// How a command prints its result.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    #[default]
    Pretty,
    Json,
    Toml,
}

/// A result as people read it. With `color` it may be bold or coloured;
/// the words are the same either way.
pub trait Pretty {
    fn pretty(&self, color: bool) -> String;
}

/// `result` as `format` prints it.
pub fn render<T: Serialize + Pretty>(
    result: &T,
    format: Format,
    color: bool,
) -> anyhow::Result<String> {
    Ok(match format {
        Format::Pretty => result.pretty(color),
        Format::Json => serde_json::to_string_pretty(result)? + "\n",
        Format::Toml => toml::to_string(result)?,
    })
}

/// Prints `result` to stdout, in colour only for a terminal.
pub fn print<T: Serialize + Pretty>(result: &T, format: Format) -> anyhow::Result<()> {
    let mut out = std::io::stdout().lock();
    let text = render(result, format, out.is_terminal())?;
    out.write_all(text.as_bytes())?;
    out.flush()?;
    Ok(())
}

/// Already rendered text to stdout, for a result printed in parts around
/// a question.
pub fn print_text(text: &str) -> anyhow::Result<()> {
    let mut out = std::io::stdout().lock();
    out.write_all(text.as_bytes())?;
    out.flush()?;
    Ok(())
}

/// A line for the person at the keys, which is never part of a result.
#[allow(clippy::print_stderr)]
pub fn note(line: &str) {
    eprintln!("{line}");
}

#[cfg(test)]
mod tests;
