//! The question `synth edit settings` asks before rebuilding an
//! out-of-date settings.lua, the one `synth edit` asks about
//! `.luarc.json`, and the one `synth uninstall --purge` asks before
//! removing synth's folders. Reads and writes through any `BufRead` and
//! `Write`, so a test can answer it.

use std::io::{self, BufRead, Write};
use std::path::Path;

/// What `synth edit settings` asks before rebuilding an out-of-date file.
pub const REBUILD: &str =
    "Prior values will be kept, formatting and comments will be lost. Continue? [y/N]";

/// What `synth edit --restore` asks before replacing a stock file the
/// user changed.
pub fn restore(path: &str) -> String {
    format!("{path} differs from stock; replace it? [y/N]")
}

/// What `synth edit --restore` asks before replacing every stock file in
/// `paths` the user changed.
pub fn restore_all(paths: &[&str]) -> String {
    let list: String = paths.iter().map(|path| format!("  {path}\n")).collect();
    format!("{list}These differ from stock; replace them? [y/N]")
}

/// What `synth edit` asks when the home folder's `.luarc.json` does not
/// load synth's definitions.
pub const LUARC: &str = ".luarc.json doesn't load synth's definitions. Add them? [y/N]";

/// What `synth uninstall --purge` asks, naming each folder it would remove.
pub fn purge(folders: &[impl AsRef<Path>]) -> String {
    let list: String = folders
        .iter()
        .map(|folder| format!("  {}\n", folder.as_ref().display()))
        .collect();
    format!("{list}Remove these folders and everything in them? [y/N]")
}

/// What `synth uninstall --purge` asks once the purge is declined.
pub const KEEP_FOLDERS: &str =
    "Settings and custom files will not be purged.\nContinue to remove binary? [Y/n]";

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

/// [`confirm`] at the terminal: stdin answers, stderr asks.
pub fn ask(question: &str, default: bool) -> io::Result<bool> {
    confirm(
        question,
        default,
        &mut io::stdin().lock(),
        &mut io::stderr(),
    )
}

/// [`uninstall`] at the terminal: stdin answers, stderr asks.
pub fn ask_uninstall(folders: &[impl AsRef<Path>]) -> io::Result<Uninstall> {
    uninstall(folders, &mut io::stdin().lock(), &mut io::stderr())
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
