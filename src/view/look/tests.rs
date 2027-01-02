use ratatui::style::Color;

use super::*;

#[test]
fn the_colors_come_from_the_settings() {
    let mut config = crate::script::config_defaults().tui;
    config.colors.shortcut = Color::Magenta;
    config.colors.navigate = Color::Cyan;
    config.colors.log_warn = Color::LightRed;
    let look = Look::new(&config);
    assert_eq!(look.color, config.colors);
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

/// Every color a name, and no background.
fn named() -> crate::spec::TuiConfig {
    let mut config = crate::script::config_defaults().tui;
    let mut look = Look::new(&config);
    for color in look.colors() {
        *color = Color::Cyan;
    }
    config.colors = look.color;
    config.colors.background = None;
    config
}

fn with_hex() -> crate::spec::TuiConfig {
    let mut config = named();
    config.colors.scope_active = Color::Rgb(0x1e, 0x90, 0xff);
    config.colors.peak_active = Color::Rgb(0xff, 0, 0);
    config
}

#[test]
fn with_truecolor_hex_stays_hex() {
    let config = with_hex();
    let events = crate::log::capture::captured(|| {
        assert!(depth(&config, Some("truecolor")));
        assert!(depth(&config, Some("24bit")));
    });
    assert!(events.is_empty());
    assert_eq!(
        Look::new(&config).color.scope_active,
        Color::Rgb(0x1e, 0x90, 0xff)
    );
}

#[test]
fn without_truecolor_hex_is_its_nearest_index() {
    let config = with_hex();
    let look = Look::new(&config).approximated();
    assert_eq!(look.color.scope_active, Color::Indexed(33));
    assert_eq!(look.color.peak_active, Color::Indexed(196));
    // names and indices are the terminal's own already
    assert_eq!(look.color.spectrum_active, config.colors.spectrum_active);
    assert_eq!(nearest(0x80, 0x80, 0x80), 244);
}

#[test]
fn an_approximation_is_said_once_and_only_for_hex() {
    let config = with_hex();
    let events = crate::log::capture::captured(|| assert!(!depth(&config, None)));
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].severity, crate::spec::Severity::Warn);
    assert_eq!(events[0].field("hex"), Some("2"));
    let plain = named();
    let events = crate::log::capture::captured(|| assert!(!depth(&plain, Some("256color"))));
    assert!(events.is_empty());
}
