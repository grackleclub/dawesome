use std::collections::BTreeMap;

use super::*;
use crate::script::config::{rewrite, source, write};
use crate::spec::Setting;

/// Each setting of `text`, an options file, by path.
fn settings(text: &str) -> BTreeMap<String, Setting> {
    let lua = lua(None).unwrap();
    let options = write::options_of(&lua, text).unwrap();
    let defaults = write::defaults(&lua, &options).unwrap();
    let mut out = Vec::new();
    let literal = write::literal(&lua).unwrap();
    write::effective(&literal, &options, &defaults, "", &mut out).unwrap();
    out.into_iter().collect()
}

fn built_in_settings() -> BTreeMap<String, Setting> {
    let lua = lua(None).unwrap();
    settings(&source::source(&lua, &BTreeMap::new()).unwrap())
}

fn promoted(source: &str) -> String {
    rewrite::promote(&current(source), "test", None)
        .unwrap()
        .unwrap()
}

#[test]
fn the_options_file_written_with_nothing_set_reads_back_the_same() {
    let lua = lua(None).unwrap();
    let once = source::source(&lua, &BTreeMap::new()).unwrap();
    let options = write::options_of(&lua, &once).unwrap();
    let twice = source::written(&lua, &options, &BTreeMap::new()).unwrap();
    assert_eq!(once, twice);
    let mut built_in = Vec::new();
    let all = write::options(&lua).unwrap();
    let defaults = write::defaults(&lua, &all).unwrap();
    let literal = write::literal(&lua).unwrap();
    write::effective(&literal, &all, &defaults, "", &mut built_in).unwrap();
    assert_eq!(settings(&once), built_in.into_iter().collect());
}

#[test]
fn a_value_the_settings_set_becomes_that_options_default() {
    let mut want = built_in_settings();
    let Setting::Integer(rows) = want["tui.log.rows"] else {
        panic!("{:?}", want["tui.log.rows"]);
    };
    // another value, at least the one row the pane must have
    let other = if rows > 1 { rows - 1 } else { rows + 1 };
    let source = format!("tui = {{ log = {{ rows = {other} }} }}");
    let after = settings(&promoted(&source));
    want.insert("tui.log.rows".to_string(), Setting::Integer(other));
    assert_eq!(after, want);
}

#[test]
fn a_list_of_constants_is_promoted_as_it_is_written() {
    let after = settings(&promoted(
        "tui = { show = { out = { daw.monitor.peak, daw.monitor.tuner } } }",
    ));
    assert_eq!(
        after["tui.show.out"],
        Setting::Text("{ daw.monitor.peak, daw.monitor.tuner }".to_string())
    );
    assert_eq!(
        after["tui.show.voice"],
        built_in_settings()["tui.show.voice"]
    );
}

#[test]
fn promoting_leaves_the_version_as_built() {
    let source = "return { version = '0.0.1', tui = { log = { rows = 9 } } }";
    // an older file is refused before it is promoted, so nothing of its
    // version can reach the defaults
    match rewrite::promote(source, "test", None).unwrap() {
        Ok(text) => assert_eq!(
            settings(&text)["version"],
            Setting::Text(env!("CARGO_PKG_VERSION").to_string())
        ),
        Err(refusal) => assert!(matches!(refusal, Refusal::Invalid(_)), "{refusal:?}"),
    }
}

#[test]
fn settings_that_do_not_load_are_refused() {
    let refused = rewrite::promote(&current("tui = { log = { rows = 'many' } }"), "test", None);
    assert!(matches!(refused.unwrap(), Err(Refusal::Invalid(_))));
}

#[test]
fn a_key_about_another_is_never_an_option() {
    let lua = lua(None).unwrap();
    let all = write::options(&lua).unwrap();
    let mut paths = Vec::new();
    let defaults = write::defaults(&lua, &all).unwrap();
    let literal = write::literal(&lua).unwrap();
    write::effective(&literal, &all, &defaults, "", &mut paths).unwrap();
    for (path, _) in paths {
        for suffix in ["_type", "_comment", "_example"] {
            assert!(!path.ends_with(suffix), "{path}");
        }
    }
}
