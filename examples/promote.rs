//! Writes `lua/config/options.lua` with the values the home folder's
//! settings.lua sets as the defaults. `mise run settings:promote` runs it
//! and formats what it wrote.

const OPTIONS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/lua/config/options.lua");

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let text = dawesome::script::config_promoted()??;
    std::fs::write(OPTIONS, text)?;
    Ok(())
}
