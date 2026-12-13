//! The question `synth custom` asks about an edited copy of a built-in
//! that has a newer default, and the one `synth config` asks before
//! rebuilding an out-of-date file, and the one `synth uninstall --purge`
//! asks before removing synth's folders. Reads and writes through any `BufRead` and
//! `Write`, so a test can answer it.

use std::io::{self, BufRead, Write};
use std::path::Path;

use super::diff::diff;

/// Lines of unchanged text around each difference `d` shows.
const CONTEXT: usize = 2;

/// What the user chose for one copy.
#[derive(Debug, PartialEq)]
pub enum Choice {
    /// replace the copy with the new built-in
    Overwrite,
    /// keep the copy as it is
    Keep,
}

/// Asks whether to overwrite `path`, the user's `copy`, with `new`. `d`
/// shows the difference, colored when `color` is set, and asks again;
/// anything else unrecognised asks again. The end of input keeps the copy,
/// so nothing is lost when no one is there to answer.
pub fn overwrite(
    path: &Path,
    copy: &str,
    new: &str,
    color: bool,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> io::Result<Choice> {
    loop {
        write!(
            output,
            "update would overwrite {} with new default (y/n/d) ",
            path.display()
        )?;
        output.flush()?;
        let mut answer = String::new();
        if input.read_line(&mut answer)? == 0 {
            writeln!(output)?;
            return Ok(Choice::Keep);
        }
        match answer.trim().to_ascii_lowercase().as_str() {
            "y" | "yes" => return Ok(Choice::Overwrite),
            "n" | "no" => return Ok(Choice::Keep),
            "d" | "diff" => {
                writeln!(output, "--- yours\n+++ new default")?;
                write!(output, "{}", diff(copy, new, CONTEXT, color))?;
            }
            _ => writeln!(
                output,
                "answer y to overwrite, n to keep yours, or d to see the difference"
            )?,
        }
    }
}

/// What `synth config` asks before rebuilding an out-of-date file.
pub const REBUILD: &str =
    "Prior values will be kept, formatting and comments will be lost. Continue? [y/N]";

/// What `synth config` asks when the `.luarc.json` beside `config.lua`
/// does not name `folder`, which holds the definition file.
pub fn luarc(folder: &Path) -> String {
    format!(
        ".luarc.json here doesn't load synth's definitions; add {} to it? [y/N]",
        folder.display()
    )
}

/// What `synth uninstall --purge` asks, naming each folder it would remove.
pub fn purge(folders: &[impl AsRef<Path>]) -> String {
    let list: String = folders
        .iter()
        .map(|folder| format!("  {}\n", folder.as_ref().display()))
        .collect();
    format!("{list}Remove these folders and everything in them? [y/N]")
}

/// What `synth uninstall --purge` asks once the purge is declined.
pub const KEEP_FOLDERS: &str = "Custom files will not be purged.\nContinue to remove binary? [Y/n]";

/// What `synth uninstall --purge` removes, by the user's answers.
#[derive(Debug, PartialEq)]
pub enum Uninstall {
    /// the binary, its PATH line, and the folders
    Purge,
    /// the binary and its PATH line; every folder stays
    Binary,
    Nothing,
}

/// Asks whether to remove `folders`, and when not, whether to remove the
/// binary alone.
pub fn uninstall(
    folders: &[impl AsRef<Path>],
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> io::Result<Uninstall> {
    if confirm(&purge(folders), false, input, output)? {
        return Ok(Uninstall::Purge);
    }
    Ok(match confirm(KEEP_FOLDERS, true, input, output)? {
        true => Uninstall::Binary,
        false => Uninstall::Nothing,
    })
}

/// Asks `question` until answered y or n. Enter alone is `default`; the
/// end of input is no.
pub fn confirm(
    question: &str,
    default: bool,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> io::Result<bool> {
    loop {
        write!(output, "{question} ")?;
        output.flush()?;
        let mut answer = String::new();
        if input.read_line(&mut answer)? == 0 {
            writeln!(output)?;
            return Ok(false);
        }
        match answer.trim().to_ascii_lowercase().as_str() {
            "" => return Ok(default),
            "y" | "yes" => return Ok(true),
            "n" | "no" => return Ok(false),
            _ => writeln!(output, "answer y or n")?,
        }
    }
}

#[cfg(test)]
mod tests;
