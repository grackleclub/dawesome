use ratatui::style::Color;

use super::super::color::{lookup, parsed, ROLES};
use super::*;
use crate::spec::Colors;

fn colors_of(source: &str) -> Colors {
    user(&current(source)).unwrap().tui.colors
}

fn picked(theme: &str) -> Colors {
    colors_of(&format!("tui = {{ theme = daw.theme.{theme} }}"))
}

/// A stock theme file's table, as Lua evaluates it.
fn stock_theme(lua: &mlua::Lua, theme: &str) -> mlua::Table {
    let source = crate::script::home::stock(&format!("theme/{theme}.lua")).unwrap();
    lua.load(source).eval().unwrap()
}

/// The color a stock theme's own file gives the role at `path`.
fn file_color(theme: &str, path: &[&str]) -> Color {
    let lua = mlua::Lua::new();
    match lookup(&stock_theme(&lua, theme), path).unwrap() {
        mlua::Value::String(text) => parsed(&text.to_string_lossy()).unwrap(),
        other => panic!("{theme}: {path:?} is {other:?}"),
    }
}

#[test]
fn each_stock_theme_loads_and_every_role_reads() {
    let lua = mlua::Lua::new();
    for theme in ["default", "dracula", "tokyonight"] {
        picked(theme);
        let table = stock_theme(&lua, theme);
        for path in ROLES {
            // the default theme keeps the terminal's own background
            if theme == "default" && *path == ["background"] {
                continue;
            }
            assert!(!lookup(&table, path).unwrap().is_nil(), "{theme}: {path:?}");
        }
    }
}

#[test]
fn picking_a_theme_draws_its_own_colors() {
    for theme in ["dracula", "tokyonight"] {
        let colors = picked(theme);
        assert_ne!(colors, picked("default"), "{theme}");
        assert_eq!(colors.navigate, file_color(theme, &["mode", "navigate"]));
        assert_eq!(
            colors.popup_background,
            file_color(theme, &["popup", "background"])
        );
        assert_eq!(colors.popup_text, file_color(theme, &["popup", "text"]));
        assert_eq!(colors.background, Some(file_color(theme, &["background"])));
    }
}

/// A home folder with the stock files and `theme/mine.lua`, which sets
/// only two roles.
fn home_with_mine(test: &str) -> TempDir {
    let home = scratch(test);
    crate::script::home::ready(&home).unwrap();
    std::fs::write(
        home.join("theme/mine.lua"),
        "return { mode = { instrument = 'magenta' }, monitor = { peak = { active = 'magenta' } } }",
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
    let mut expected = picked("default");
    expected.instrument = Color::Magenta;
    expected.peak_active = Color::Magenta;
    assert_eq!(colors, expected);
}

#[test]
fn a_setting_wins_over_the_theme_for_its_role_only() {
    let colors = colors_of(
        "tui = { theme = daw.theme.dracula, color = { monitor = { spectrum = { muted = 'magenta' } } } }",
    );
    let mut expected = picked("dracula");
    expected.spectrum_muted = Color::Magenta;
    assert_eq!(colors, expected);
}

#[test]
fn a_color_is_a_name_an_index_or_hex() {
    let colors = colors_of(
        r##"tui = { color = { mode = { navigate = "light_cyan" }, monitor = { peak = { active = 208 }, scope = { active = "#1e90ff" } }, background = "black" } }"##,
    );
    assert_eq!(colors.navigate, Color::LightCyan);
    assert_eq!(colors.peak_active, Color::Indexed(208));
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

    // uncommented, the theme line picks the built-in theme
    let all = run(
        &lua,
        &super::super::lacking::uncommented(&lua, &template),
        "test",
    )
    .unwrap();
    let tui: mlua::Table = all.get("tui").unwrap();
    let theme: mlua::Table = tui.get("theme").unwrap();
    let constant = |theme: &mlua::Table| {
        let meta = theme.metatable().expect("a theme");
        meta.get::<String>("constant").unwrap()
    };
    let options = super::super::built_in(&lua).unwrap();
    let built_in_tui: mlua::Table = options.get("tui").unwrap();
    let built_in: mlua::Table = built_in_tui.get("theme").unwrap();
    assert_eq!(constant(&theme), constant(&built_in));
    for group in ["mode", "shortcut", "graph", "popup"] {
        assert!(tui.get::<mlua::Value>(group).unwrap().is_nil(), "{group}");
    }
    let meter: mlua::Table = tui.get("meter").unwrap();
    for role in ["ok", "warn", "danger", "inactive", "max"] {
        assert!(meter.get::<mlua::Value>(role).unwrap().is_nil(), "{role}");
    }
    let log: mlua::Table = tui.get("log").unwrap();
    assert!(log.get::<mlua::Value>("color").unwrap().is_nil());
    assert!(tui.get::<mlua::Value>("monitor").unwrap().is_nil());
    assert!(!template.contains("palette"));
}

#[test]
fn a_rewrite_keeps_the_theme_and_its_overrides() {
    let home = scratch("rewrite-theme");
    crate::script::home::ready(&home).unwrap();
    let template = template().unwrap();
    let theme = "theme = daw.theme.dracula, color = { popup = { key = 'red' } },";
    let source: String = template
        .replace(env!("CARGO_PKG_VERSION"), "0.0.1")
        .lines()
        // an older release's file, which lacks an option
        .filter(|line| !line.trim_start().starts_with("-- rows ="))
        .map(|line| match line.trim_start().starts_with("-- theme =") {
            true => format!("{theme}\n"),
            false => format!("{line}\n"),
        })
        .collect();
    assert_ne!(source, template);
    let written = match rewrite(&source, "test", Some(&home)).unwrap() {
        Rewritten::Updated { text, .. } => text,
        other => panic!("{other:?}"),
    };
    let colors = resolve(Some((&written, "test")), Some(&home))
        .unwrap()
        .tui
        .colors;
    let mut expected = picked("dracula");
    expected.popup_key = Color::Red;
    assert_eq!(colors, expected);
}

#[test]
fn a_file_without_a_background_is_not_out_of_date() {
    assert_eq!(lacking(&template().unwrap(), "test", None).unwrap(), None);
}

#[test]
fn a_setting_overrides_a_tuner_role() {
    let colors =
        colors_of("tui = { color = { monitor = { tuner = { exact = 'red', grid = 240 } } } }");
    assert_eq!(colors.tuner_exact, Color::Red);
    assert_eq!(colors.tuner_grid, Color::Indexed(240));
}

#[test]
fn the_default_theme_colors_the_strip() {
    let colors = picked("default");
    assert_eq!(colors.key_white, Color::White);
    assert_eq!(colors.key_black, Color::Black);
    assert_eq!(colors.key_background, Color::Gray);
    assert_eq!(colors.key_pressed, Color::Green);
    assert_eq!(colors.key_above, Color::LightMagenta);
    assert_eq!(colors.key_below, Color::Magenta);
}
