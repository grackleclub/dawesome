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
            spectrum_muted: Color::Gray,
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
            popup_background: Color::DarkGray,
            popup_key: Color::Blue,
            popup_text: Color::White,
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
         neutral_dark = 'dark_gray', neutral_light = 'gray', text = 'black', \
         surface = { secondary = 'gray' } }",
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
        let mut colors = Vec::new();
        leaves(&palette, "", &mut colors);
        for (key, value) in &colors {
            assert!(
                super::super::color::parsed(value).is_some(),
                "{theme}.{key} = {value}"
            );
        }
        // default leaves the frame's surface to the terminal
        let surfaces = if theme == "default" { 1 } else { 2 };
        assert_eq!(colors.len(), 7 + surfaces, "{theme}");
    }
}

/// Each color in `palette`, by its path.
fn leaves(palette: &mlua::Table, prefix: &str, out: &mut Vec<(String, String)>) {
    for pair in palette.pairs::<String, mlua::Value>() {
        let (key, value) = pair.unwrap();
        match value {
            mlua::Value::Table(nested) => leaves(&nested, &format!("{prefix}{key}."), out),
            mlua::Value::String(text) => {
                out.push((format!("{prefix}{key}"), text.to_string_lossy()))
            }
            other => panic!("{prefix}{key} = {other:?}"),
        }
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
    assert_eq!(colors.popup_background, Color::Rgb(0x44, 0x47, 0x5a));
    assert_eq!(colors.popup_text, Color::Rgb(0xf8, 0xf8, 0xf2));
    assert_eq!(colors.background, Some(Color::Rgb(0x28, 0x2a, 0x36)));
    let night = themed("tokyonight");
    assert_eq!(night.navigate, Color::Rgb(0x7a, 0xa2, 0xf7));
    assert_eq!(night.popup_background, Color::Rgb(0x29, 0x2e, 0x42));
    assert_eq!(night.background, Some(Color::Rgb(0x1a, 0x1b, 0x26)));
    let default = themed("default");
    assert_eq!(default.background, None);
    assert_eq!(default.popup_background, Color::DarkGray);
    assert_eq!(default.popup_text, Color::White);
}

#[test]
fn a_file_without_a_background_is_not_out_of_date() {
    assert_eq!(lacking(&template().unwrap(), "test", None).unwrap(), None);
}

#[test]
fn a_setting_may_take_a_nested_palette_color() {
    let source = template()
        .unwrap()
        .replace("daw.theme.default", "daw.theme.dracula")
        .replace(
            "navigate = palette.primary,",
            "navigate = palette.surface.secondary,",
        );
    let colors = user(&source).unwrap().tui.colors;
    assert_eq!(colors.navigate, Color::Rgb(0x44, 0x47, 0x5a));
    assert_eq!(colors.shortcut, Color::Rgb(0xbd, 0x93, 0xf9));
}

#[test]
fn the_template_writes_a_nested_palette_color_by_its_path() {
    let lua = lua(None).unwrap();
    let written = run(&lua, &template().unwrap(), "test").unwrap();
    let tui: mlua::Table = written.get("tui").unwrap();
    let popup: mlua::Table = tui.get("popup").unwrap();
    let colors: mlua::Table = popup.get("color").unwrap();
    let background: mlua::Table = colors.get("background").unwrap();
    let meta = background.metatable().expect("a palette color");
    assert_eq!(
        meta.get::<String>("constant").unwrap(),
        "palette.surface.secondary"
    );
}

#[test]
fn a_rewrite_keeps_a_nested_palette_color() {
    let home = scratch("nested-rewrite");
    crate::script::home::ready(&home).unwrap();
    let source = template()
        .unwrap()
        .replace("daw.theme.default", "daw.theme.dracula")
        .replace(
            "navigate = palette.primary,",
            "navigate = palette.surface.secondary,",
        )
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
    assert_eq!(colors.navigate, Color::Rgb(0x44, 0x47, 0x5a));
}

#[test]
fn a_bad_nested_theme_color_names_its_theme_and_path() {
    let home = scratch("bad-theme");
    crate::script::home::ready(&home).unwrap();
    let dracula = crate::script::home::stock("theme/dracula.lua").unwrap();
    std::fs::write(
        home.join("theme/bad.lua"),
        // only surface.secondary: neutral_dark shares its color
        dracula.replace("secondary = \"#44475a\"", "secondary = \"chartreuse\""),
    )
    .unwrap();
    let source = template()
        .unwrap()
        .replace("daw.theme.default", "daw.theme.bad");
    let error = resolve(Some((&source, "test")), Some(&home)).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::ThemeColor { theme, key, .. }
            if theme == "bad" && key == "surface.secondary"),
        "{:?}",
        error.kind()
    );
}
