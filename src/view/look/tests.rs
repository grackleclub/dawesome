use ratatui::style::Color;

use super::*;

#[test]
fn the_colours_come_from_the_settings() {
    let mut config = crate::script::config_defaults().tui;
    config.colour_shortcut = Color::Magenta;
    config.colour_navigate = Color::Cyan;
    config.colour_instrument = Color::Blue;
    let look = Look::new(&config);
    assert_eq!(look.shortcut, Color::Magenta);
    assert_eq!(look.navigate, Color::Cyan);
    assert_eq!(look.instrument, Color::Blue);
}

#[test]
fn the_message_colours_come_from_the_settings() {
    let mut config = crate::script::config_defaults().tui;
    config.colour_warn = Color::Magenta;
    config.colour_error = Color::LightRed;
    config.colour_dim = Color::Gray;
    let look = Look::new(&config);
    assert_eq!(look.warn, Color::Magenta);
    assert_eq!(look.error, Color::LightRed);
    assert_eq!(look.dim, Color::Gray);
}
