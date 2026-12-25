//! Writes `lua/config/options.lua` with the values the home folder's
//! settings.lua sets as the defaults. `mise run settings:promote` runs it
//! and formats what it wrote.

use std::process::ExitCode;

const OPTIONS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/lua/config/options.lua");

fn main() -> ExitCode {
    let text = match dawesome::script::config_promoted() {
        Ok(Ok(text)) => text,
        Ok(Err(refusal)) => {
            eprintln!("settings.lua cannot be promoted: {refusal}");
            return ExitCode::FAILURE;
        }
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    match std::fs::write(OPTIONS, text) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("writing {OPTIONS}: {error}");
            ExitCode::FAILURE
        }
    }
}
