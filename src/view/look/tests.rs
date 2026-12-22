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

#[test]
fn words_keep_their_own_ink_and_the_rest_take_the_terminals() {
    let mut spans = [
        ratatui::text::Span::raw("plain"),
        ratatui::text::Span::styled("blue", Style::new().fg(Color::Blue)),
    ];
    own_ink(&mut spans);
    assert_eq!(
        spans.map(|span| span.style.fg),
        [Some(Color::Reset), Some(Color::Blue)]
    );
}
