//! Device files: `devices/<slug>.lua` in the custom folder, one per MIDI
//! device seen, so a scene names a device by value,
//! `synth.custom.devices.keystep`, never by the string it reports.

use std::fs;
use std::path::Path;

use super::Error;

/// The kind folder device files go in.
const DIR: &str = "devices";

/// Writes a file for each of the device `names` that has none, leaving
/// every existing file alone. Returns what it wrote, as
/// `devices/<slug>.lua`.
pub fn capture(custom: &Path, names: &[String]) -> Result<Vec<String>, Error> {
    let dir = custom.join(DIR);
    let mut wrote = Vec::new();
    for name in names {
        let slug = slug(name);
        if slug.is_empty() {
            continue;
        }
        let path = dir.join(format!("{slug}.lua"));
        if path.exists() {
            continue;
        }
        fs::create_dir_all(&dir).map_err(|error| Error::io("create", &dir, error))?;
        fs::write(&path, file(name, &slug)).map_err(|error| Error::io("write", &path, error))?;
        wrote.push(format!("{DIR}/{slug}.lua"));
    }
    Ok(wrote)
}

/// `name` lowercased, each run of anything but letters and digits one
/// dash, none at either end.
fn slug(name: &str) -> String {
    let mut slug = String::new();
    for ch in name.chars().flat_map(char::to_lowercase) {
        if ch.is_alphanumeric() {
            slug.push(ch);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.trim_end_matches('-').to_string()
}

/// The source of the file for the device reporting `name`.
fn file(name: &str, slug: &str) -> String {
    let identifier = slug
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && slug.chars().all(|ch| ch.is_ascii_alphanumeric());
    let path = match identifier {
        true => format!("synth.custom.devices.{slug}"),
        false => format!("synth.custom.devices[\"{slug}\"]"),
    };
    format!(
        "-- Written by `synth custom` when this device was first connected.\n\
         -- A scene plays from it with\n\
         --   synth.input.midi({{ device = {path} }})\n\
         return synth.input.midi.device({{ name = {} }})\n",
        quoted(name)
    )
}

/// `text` as a Lua string literal.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            ch if ch.is_control() => {
                let mut buf = [0; 4];
                for byte in ch.encode_utf8(&mut buf).bytes() {
                    out.push_str(&format!("\\{byte:03}"));
                }
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests;
