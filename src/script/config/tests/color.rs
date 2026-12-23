use ratatui::style::Color;

use super::*;
use crate::spec::Colors;

/// The default theme's roles.
fn default_colors() -> Colors {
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
}

fn rgb(hex: u32) -> Color {
    let [_, r, g, b] = hex.to_be_bytes();
    Color::Rgb(r, g, b)
}

/// Dracula's roles, from its palette.
fn dracula_colors() -> Colors {
    let (primary, accent, warn, error) =
        (rgb(0xbd93f9), rgb(0x50fa7b), rgb(0xf1fa8c), rgb(0xff5555));
    let (dark, light, text) = (rgb(0x44475a), rgb(0x6272a4), rgb(0xf8f8f2));
    Colors {
        background: Some(rgb(0x282a36)),
        navigate: primary,
        instrument: accent,
        shortcut: primary,
        gain_active: accent,
        gain_warn: warn,
        gain_clip: error,
        gain_muted: warn,
        gain_floor: primary,
        scope_active: accent,
        scope_muted: warn,
        scope_grid: dark,
        spectrum_active: accent,
        spectrum_muted: light,
        graph_inactive: dark,
        meter_ok: accent,
        meter_warn: warn,
        meter_danger: error,
        meter_inactive: dark,
        meter_max: light,
        log_error: error,
        log_warn: warn,
        log_info: accent,
        log_debug: primary,
        log_trace: Color::Magenta,
        log_inactive: dark,
        popup_border: warn,
        popup_background: dark,
        popup_key: primary,
        popup_text: text,
        popup_shadow: Color::Black,
        popup_under: dark,
    }
}

fn colors_of(source: &str) -> Colors {
    user(&current(source)).unwrap().tui.colors
}

#[test]
fn each_color_defaults_to_the_default_themes_role() {
    assert_eq!(resolve(None, None).unwrap().tui.colors, default_colors());
}

#[test]
fn picking_dracula_moves_every_role() {
    assert_eq!(
        colors_of("tui = { theme = daw.theme.dracula }"),
        dracula_colors()
    );
}

#[test]
fn tokyonight_loads_with_its_own_surfaces() {
    let colors = colors_of("tui = { theme = daw.theme.tokyonight }");
    assert_eq!(colors.navigate, rgb(0x7aa2f7));
    assert_eq!(colors.popup_background, rgb(0x292e42));
    assert_eq!(colors.popup_text, rgb(0xc0caf5));
    assert_eq!(colors.background, Some(rgb(0x1a1b26)));
}

#[test]
fn each_stock_theme_sets_every_role() {
    let lua = lua(None).unwrap();
    for theme in ["default", "dracula", "tokyonight"] {
        let source = crate::script::home::stock(&format!("theme/{theme}.lua")).unwrap();
        let table: mlua::Table = lua.load(source).eval().unwrap();
        for path in super::super::color::ROLES {
            // the default theme keeps the terminal's own background
            if theme == "default" && *path == ["background"] {
                continue;
            }
            let mut value = mlua::Value::Table(table.clone());
            for key in *path {
                value = match value {
                    mlua::Value::Table(inner) => inner.get(*key).unwrap(),
                    other => panic!("{theme}: {path:?} at {other:?}"),
                };
            }
            assert!(!value.is_nil(), "{theme}: {path:?}");
        }
    }
}

/// A home folder with the stock files and `theme/mine.lua`, which sets
/// only two roles.
fn home_with_mine(test: &str) -> TempDir {
    let home = scratch(test);
    crate::script::home::ready(&home).unwrap();
    std::fs::write(
        home.join("theme/mine.lua"),
        "return { mode = { instrument = 'magenta' }, monitor = { gain = { active = 'magenta' } } }",
    )
    .unwrap();
    home
}

#[test]
fn a_theme_missing_a_role_takes_the_default_themes() {
    let home = home_with_mine("partial-theme");
    let source = current("tui = { theme = daw.theme.mine }");
    let colors = resolve(Some((&source, "test")), Some(&home))
        .unwrap()
        .tui
        .colors;
    let mut expected = default_colors();
    expected.instrument = Color::Magenta;
    expected.gain_active = Color::Magenta;
    assert_eq!(colors, expected);
}

#[test]
fn a_setting_wins_over_the_theme_for_its_role_only() {
    let colors = colors_of(
        "tui = { theme = daw.theme.dracula, color = { monitor = { spectrum = { muted = 'magenta' } } } }",
    );
    let mut expected = dracula_colors();
    expected.spectrum_muted = Color::Magenta;
    assert_eq!(colors, expected);
}

#[test]
fn a_color_is_a_name_an_index_or_hex() {
    let colors = colors_of(
        r##"tui = { color = { mode = { navigate = "light_cyan" }, monitor = { gain = { active = 208 }, scope = { active = "#1e90ff" } }, background = "black" } }"##,
    );
    assert_eq!(colors.navigate, Color::LightCyan);
    assert_eq!(colors.gain_active, Color::Indexed(208));
    assert_eq!(colors.scope_active, Color::Rgb(0x1e, 0x90, 0xff));
    assert_eq!(colors.background, Some(Color::Black));
}

#[test]
fn a_setting_that_is_no_color_is_an_error_at_its_path() {
    for color in [
        "'mauve'",
        "'#12345'",
        "'#1234567'",
        "'#gggggg'",
        "'10'",
        "''",
        "256",
        "-1",
        "1.5",
        "true",
        "{}",
    ] {
        let source = current(&format!(
            "tui = {{ color = {{ popup = {{ key = {color} }} }} }}"
        ));
        let error = user(&source).unwrap_err();
        assert!(
            matches!(error.kind(), ErrorKind::UnknownColor { field, .. }
                if field == "tui.color.popup.key"),
            "{color}: {:?}",
            error.kind()
        );
    }
}

#[test]
fn a_setting_for_no_role_is_an_error() {
    for (source, unknown) in [
        ("tui = { color = { popup = { keys = 'red' } } }", "keys"),
        ("tui = { color = { pop = { key = 'red' } } }", "pop"),
    ] {
        let error = user(&current(source)).unwrap_err();
        assert!(
            matches!(error.kind(), ErrorKind::UnknownField { field, .. } if field == unknown),
            "{source}: {:?}",
            error.kind()
        );
    }
}

#[test]
fn a_bad_role_in_a_theme_file_names_the_theme_and_the_role() {
    let home = scratch("bad-theme");
    crate::script::home::ready(&home).unwrap();
    let dracula = crate::script::home::stock("theme/dracula.lua").unwrap();
    let bad = dracula.replace(
        "background = palette.surface.secondary",
        "background = \"chartreuse\"",
    );
    assert_ne!(bad, dracula);
    std::fs::write(home.join("theme/bad.lua"), bad).unwrap();
    let source = current("tui = { theme = daw.theme.bad }");
    let error = resolve(Some((&source, "test")), Some(&home)).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::ThemeColor { theme, key, .. }
            if theme == "bad" && key == "popup.background"),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_bad_role_in_a_theme_table_names_its_setting() {
    let error = user(&current(
        "tui = { theme = { mode = { navigate = 'mauve' } } }",
    ))
    .unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::UnknownColor { field, .. }
            if field == "tui.theme.mode.navigate"),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_theme_is_a_table_never_a_name() {
    let error = user(&current("tui = { theme = 'dracula' }")).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::WrongType { .. }),
        "{:?}",
        error.kind()
    );
}

#[test]
fn the_template_picks_the_theme_in_a_comment_and_sets_no_color() {
    let lua = lua(None).unwrap();
    let template = template().unwrap();
    let written = run(&lua, &template, "test").unwrap();
    let tui: mlua::Table = written.get("tui").unwrap();
    assert!(tui.get::<mlua::Value>("theme").unwrap().is_nil());
    assert!(tui.get::<mlua::Value>("color").unwrap().is_nil());

    // uncommented, the theme line picks the default theme
    let all = run(
        &lua,
        &super::super::lacking::uncommented(&lua, &template),
        "test",
    )
    .unwrap();
    let tui: mlua::Table = all.get("tui").unwrap();
    let theme: mlua::Table = tui.get("theme").unwrap();
    let meta = theme.metatable().expect("a theme");
    assert_eq!(meta.get::<String>("constant").unwrap(), "daw.theme.default");
    for group in ["mode", "shortcut", "graph", "meter", "popup"] {
        assert!(tui.get::<mlua::Value>(group).unwrap().is_nil(), "{group}");
    }
    let log: mlua::Table = tui.get("log").unwrap();
    assert!(log.get::<mlua::Value>("color").unwrap().is_nil());
    let monitor: mlua::Table = tui.get("monitor").unwrap();
    for group in ["gain", "scope", "spectrum"] {
        assert!(
            monitor.get::<mlua::Value>(group).unwrap().is_nil(),
            "{group}"
        );
    }
    assert!(!template.contains("palette"));
}

#[test]
fn a_rewrite_keeps_the_theme_and_its_overrides() {
    let home = scratch("rewrite-theme");
    crate::script::home::ready(&home).unwrap();
    let template = template().unwrap();
    let source = template
        .replace(
            "-- theme = daw.theme.default,",
            "theme = daw.theme.dracula, color = { popup = { key = 'red' } },",
        )
        // an older release's file, which lacks an option
        .replace(env!("CARGO_PKG_VERSION"), "0.0.1")
        .replace("-- rows = 4,", "--");
    assert_ne!(source, template);
    let written = match rewrite(&source, "test", Some(&home)).unwrap() {
        Rewritten::Updated { text, .. } => text,
        other => panic!("{other:?}"),
    };
    let colors = resolve(Some((&written, "test")), Some(&home))
        .unwrap()
        .tui
        .colors;
    let mut expected = dracula_colors();
    expected.popup_key = Color::Red;
    assert_eq!(colors, expected);
}

#[test]
fn a_file_without_a_background_is_not_out_of_date() {
    assert_eq!(lacking(&template().unwrap(), "test", None).unwrap(), None);
}
