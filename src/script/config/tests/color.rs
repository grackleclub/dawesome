use ratatui::style::Color;

use super::*;
use crate::spec::Colors;

#[test]
fn each_color_defaults_to_its_palette_entry() {
    let colors = resolve(None, None).unwrap().tui.colors;
    assert_eq!(
        colors,
        Colors {
            background: None,
            navigate: Color::Blue,
            instrument: Color::Green,
            shortcut: Color::Blue,
            gain_active: Color::Green,
            gain_warn: Color::Yellow,
            gain_clip: Color::Red,
            gain_muted: Color::Yellow,
            gain_floor: Color::Blue,
            scope_active: Color::Green,
            scope_muted: Color::Yellow,
            scope_grid: Color::DarkGray,
            spectrum_active: Color::Green,
            spectrum_muted: Color::Yellow,
            graph_inactive: Color::DarkGray,
            meter_ok: Color::Green,
            meter_warn: Color::Yellow,
            meter_danger: Color::Red,
            meter_inactive: Color::DarkGray,
            meter_max: Color::Gray,
            log_error: Color::Red,
            log_warn: Color::Yellow,
            log_info: Color::Green,
            log_debug: Color::Blue,
            log_trace: Color::Magenta,
            log_inactive: Color::DarkGray,
            popup_border: Color::Yellow,
            popup_background: Color::Gray,
            popup_key: Color::Blue,
            popup_text: Color::Black,
            popup_shadow: Color::Black,
            popup_under: Color::DarkGray,
        }
    );
}

#[test]
fn a_color_is_a_name_an_index_or_hex() {
    let source = current(
        r##"tui = { mode = { color = { navigate = "light_cyan" } }, monitor = { gain = { color = { active = 208 } }, scope = { color = { active = "#1e90ff" } } } }"##,
    );
    let colors = user(&source).unwrap().tui.colors;
    assert_eq!(colors.navigate, Color::LightCyan);
    assert_eq!(colors.gain_active, Color::Indexed(208));
    assert_eq!(colors.scope_active, Color::Rgb(0x1e, 0x90, 0xff));
}

#[test]
fn a_color_that_is_no_name_or_hex_is_an_error_at_its_path() {
    for color in [
        "mauve",
        "chartreuse",
        "#12345",
        "#1234567",
        "#gggggg",
        "10",
        "",
    ] {
        let source = current(&format!(
            "tui = {{ popup = {{ color = {{ key = {color:?} }} }} }}"
        ));
        let error = user(&source).unwrap_err();
        assert!(
            matches!(error.kind(), ErrorKind::UnknownColor { field, .. }
                if field == "tui.popup.color.key"),
            "{color}: {:?}",
            error.kind()
        );
    }
}

/// A home folder with the stock files and `theme/mine.lua`, its accent
/// magenta.
fn home_with_mine(test: &str) -> TempDir {
    let home = scratch(test);
    crate::script::home::ready(&home).unwrap();
    std::fs::write(
        home.join("theme/mine.lua"),
        "return { primary = 'blue', accent = 'magenta', warn = 'yellow', error = 'red', \
         neutral_dark = 'dark_gray', neutral_light = 'gray', text = 'black' }",
    )
    .unwrap();
    home
}

#[test]
fn another_theme_moves_every_entry_that_uses_its_color() {
    let home = home_with_mine("another-theme");
    let source = template()
        .unwrap()
        .replace("daw.theme.default", "daw.theme.mine");
    let colors = resolve(Some((&source, "test")), Some(&home))
        .unwrap()
        .tui
        .colors;
    for accent in [
        colors.instrument,
        colors.gain_active,
        colors.scope_active,
        colors.spectrum_active,
        colors.meter_ok,
        colors.log_info,
    ] {
        assert_eq!(accent, Color::Magenta);
    }
    assert_eq!(colors.navigate, Color::Blue);
}

#[test]
fn overriding_one_entry_moves_only_that_one() {
    let source = template()
        .unwrap()
        .replace("instrument = palette.accent,", "instrument = \"cyan\",");
    let colors = user(&source).unwrap().tui.colors;
    assert_eq!(colors.instrument, Color::Cyan);
    assert_eq!(colors.gain_active, Color::Green);
    assert_eq!(colors.meter_ok, Color::Green);
}

#[test]
fn the_template_names_each_color_from_the_palette() {
    let lua = lua(None).unwrap();
    let written = run(&lua, &template().unwrap(), "test").unwrap();
    let tui: mlua::Table = written.get("tui").unwrap();
    let mode: mlua::Table = tui.get("mode").unwrap();
    let colors: mlua::Table = mode.get("color").unwrap();
    let navigate: mlua::Table = colors.get("navigate").unwrap();
    let meta = navigate.metatable().expect("a palette color");
    assert_eq!(meta.get::<String>("constant").unwrap(), "palette.primary");
    assert_eq!(meta.get::<String>("theme").unwrap(), "default");
    assert_eq!(meta.get::<String>("color").unwrap(), "blue");
}

#[test]
fn a_rewrite_keeps_the_theme_it_was_given() {
    let home = home_with_mine("rewrite-theme");
    let source = template()
        .unwrap()
        .replace("daw.theme.default", "daw.theme.mine")
        // an older release's file, which lacks an option
        .replace(env!("CARGO_PKG_VERSION"), "0.0.1")
        .replace("-- rows = 4,", "--");
    let written = match rewrite(&source, "test", Some(&home)).unwrap() {
        Rewritten::Updated { text, .. } => text,
        other => panic!("{other:?}"),
    };
    let colors = resolve(Some((&written, "test")), Some(&home))
        .unwrap()
        .tui
        .colors;
    assert_eq!(colors.instrument, Color::Magenta);
}

#[test]
fn each_stock_theme_loads_and_every_color_reads() {
    let lua = lua(None).unwrap();
    for theme in ["default", "dracula", "tokyonight"] {
        let source = crate::script::home::stock(&format!("theme/{theme}.lua")).unwrap();
        let palette: mlua::Table = lua.load(source).eval().unwrap();
        let mut count = 0;
        for pair in palette.pairs::<String, String>() {
            let (key, value) = pair.unwrap();
            assert!(
                super::super::color::parsed(&value).is_some(),
                "{theme}.{key} = {value}"
            );
            count += 1;
        }
        let background = usize::from(theme != "default");
        assert_eq!(count, 7 + background, "{theme}");
    }
}

fn themed(theme: &str) -> Colors {
    let source = template()
        .unwrap()
        .replace("daw.theme.default", &format!("daw.theme.{theme}"));
    user(&source).unwrap().tui.colors
}

#[test]
fn naming_dracula_moves_the_colors_and_paints_its_background() {
    let colors = themed("dracula");
    assert_eq!(colors.navigate, Color::Rgb(0xbd, 0x93, 0xf9));
    assert_eq!(colors.instrument, Color::Rgb(0x50, 0xfa, 0x7b));
    assert_eq!(colors.popup_background, Color::Rgb(0x62, 0x72, 0xa4));
    assert_eq!(colors.popup_text, Color::Rgb(0xf8, 0xf8, 0xf2));
    assert_eq!(colors.background, Some(Color::Rgb(0x28, 0x2a, 0x36)));
    let night = themed("tokyonight");
    assert_eq!(night.navigate, Color::Rgb(0x7a, 0xa2, 0xf7));
    assert_eq!(night.background, Some(Color::Rgb(0x1a, 0x1b, 0x26)));
    assert_eq!(themed("default").background, None);
}

#[test]
fn a_file_without_a_background_is_not_out_of_date() {
    assert_eq!(lacking(&template().unwrap(), "test", None).unwrap(), None);
}
