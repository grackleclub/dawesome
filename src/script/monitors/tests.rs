use super::*;
use crate::graph::Monitor;

fn lua() -> mlua::Lua {
    let lua = mlua::Lua::new();
    crate::script::lua_register(&lua, None, None).unwrap();
    lua
}

fn eval(lua: &mlua::Lua, source: &str) -> mlua::Value {
    crate::script::sandbox::chunk(lua, source, "test")
        .and_then(mlua::chunk::Chunk::eval)
        .unwrap()
}

#[test]
fn each_monitor_is_a_value_of_its_own() {
    let lua = lua();
    let monitors: Vec<mlua::Value> = NAMES
        .iter()
        .map(|name| eval(&lua, &format!("return daw.monitor.{name}")))
        .collect();
    for (i, a) in monitors.iter().enumerate() {
        assert!(matches!(a, mlua::Value::Table(_)), "{}", NAMES[i]);
        for b in &monitors[i + 1..] {
            assert_ne!(a, b);
        }
    }
}

#[test]
fn a_list_of_monitors_reads_as_shown_flags_by_monitor() {
    let lua = lua();
    let list = eval(&lua, "return { daw.monitor.peak, daw.monitor.tuner }");
    // oscilloscope, spectrum, peak, peak_history, tuner
    assert_eq!(
        shown(&lua, &list).unwrap(),
        Ok([false, false, true, false, true])
    );
    let every = eval(
        &lua,
        "return { daw.monitor.tuner, daw.monitor.oscilloscope, daw.monitor.spectrum, daw.monitor.peak, daw.monitor.peak_history }",
    );
    assert_eq!(shown(&lua, &every).unwrap(), Ok([true; Monitor::COUNT]));
    let none = eval(&lua, "return {}");
    assert_eq!(shown(&lua, &none).unwrap(), Ok([false; Monitor::COUNT]));
}

#[test]
fn anything_but_a_list_of_monitors_is_named() {
    let lua = lua();
    for (source, got) in [
        (r#"return { "g" }"#, r#""g""#),
        (r#"return "og""#, r#""og""#),
        (
            "return { daw.monitor.peak, daw.output.audio }",
            "daw.output.audio",
        ),
        ("return { gain = daw.monitor.peak }", "a table"),
    ] {
        let value = eval(&lua, source);
        assert_eq!(
            shown(&lua, &value).unwrap(),
            Err(got.to_string()),
            "{source}"
        );
    }
}

#[test]
fn each_name_indexes_its_monitors_flag() {
    for (i, monitor) in crate::graph::Monitor::ALL.into_iter().enumerate() {
        assert_eq!(monitor as usize, i);
        let word = crate::view::node::word(monitor).0;
        let name: String = word
            .to_lowercase()
            .replace(' ', "_")
            .replace(['(', ')'], "");
        assert_eq!(NAMES[i], name);
    }
}
