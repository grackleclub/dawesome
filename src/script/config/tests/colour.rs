use ratatui::style::Color;

use super::*;

#[test]
fn colour_defaults() {
    let tui = resolve(None).unwrap().tui;
    assert_eq!(tui.colour_shortcut, Color::Yellow);
    assert_eq!(tui.colour_normal, Color::Blue);
    assert_eq!(tui.colour_instrument, Color::Green);
    assert_eq!(tui.colour_warn, Color::Yellow);
    assert_eq!(tui.colour_error, Color::Red);
    assert_eq!(tui.colour_dim, Color::DarkGray);
}

#[test]
fn a_user_sets_a_colour() {
    let source = current(r#"tui = { colour = { instrument = "light_cyan", normal = "magenta" } }"#);
    let tui = user(&source).unwrap().tui;
    assert_eq!(tui.colour_instrument, Color::LightCyan);
    assert_eq!(tui.colour_normal, Color::Magenta);
    assert_eq!(tui.colour_shortcut, Color::Yellow);
}

#[test]
fn a_user_sets_the_message_colours() {
    let source =
        current(r#"tui = { colour = { warn = "magenta", error = "light_red", dim = "gray" } }"#);
    let tui = user(&source).unwrap().tui;
    assert_eq!(tui.colour_warn, Color::Magenta);
    assert_eq!(tui.colour_error, Color::LightRed);
    assert_eq!(tui.colour_dim, Color::Gray);
}

#[test]
fn a_colour_without_a_name_is_an_error() {
    for colour in ["mauve", "#ff0000", "10", ""] {
        let source = current(&format!("tui = {{ colour = {{ shortcut = {colour:?} }} }}"));
        let error = user(&source).unwrap_err();
        assert!(
            matches!(error.kind(), ErrorKind::UnknownColour { field, .. }
                if field == "tui.colour.shortcut"),
            "{colour}: {:?}",
            error.kind()
        );
    }
}

#[test]
fn a_colour_that_is_not_text_is_an_error() {
    let source = current("tui = { colour = { shortcut = 3 } }");
    assert!(user(&source).is_err());
}
