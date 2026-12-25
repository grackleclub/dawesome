use super::*;
use crate::spec::Setting;

#[test]
fn every_option_is_listed_once_in_order() {
    let config = resolve(None, None).unwrap();
    let lua = lua(None).unwrap();
    let mut every = Vec::new();
    write::absent(
        &write::options(&lua).unwrap(),
        &lua.create_table().unwrap(),
        "",
        &mut every,
    )
    .unwrap();
    let paths: Vec<&str> = config
        .settings
        .iter()
        .map(|(path, _)| path.as_str())
        .collect();
    assert_eq!(paths, every);
}

fn setting<'a>(config: &'a Config, path: &str) -> &'a Setting {
    &config
        .settings
        .iter()
        .find(|(at, _)| at == path)
        .unwrap_or_else(|| panic!("{path}"))
        .1
}

#[test]
fn a_changed_option_carries_its_new_value_and_type() {
    let config = user(
        "return { input = { queue = 512 }, tui = { poll = 20.5, diagnostics = { visible = true } } }",
    )
    .unwrap();
    assert_eq!(setting(&config, "input.queue"), &Setting::Integer(512));
    assert_eq!(setting(&config, "tui.poll"), &Setting::Number(20.5));
    assert_eq!(
        setting(&config, "tui.diagnostics.visible"),
        &Setting::Boolean(true)
    );
}

#[test]
fn a_number_written_whole_is_still_a_number() {
    let config = user("return { tui = { poll = 20 } }").unwrap();
    assert_eq!(setting(&config, "tui.poll"), &Setting::Number(20.0));
}

#[test]
fn a_constant_is_its_lua_source() {
    let config = user(&current(
        "log = { level = daw.log.level.error }, tui = { theme = daw.theme.dracula }",
    ))
    .unwrap();
    assert_eq!(
        setting(&config, "log.level"),
        &Setting::Text("daw.log.level.error".to_string())
    );
    assert_eq!(
        setting(&config, "tui.theme"),
        &Setting::Text("daw.theme.dracula".to_string())
    );
    assert!(config.settings.iter().all(|(path, _)| path != "tui.color"));
    let set = user("return { tui = { color = { popup = { key = 'red' } } } }").unwrap();
    assert_eq!(
        setting(&set, "tui.color"),
        &Setting::Text("{ popup = { key = \"red\" } }".to_string())
    );
}
