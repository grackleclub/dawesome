use super::*;
use crate::script::tests::TempDir;

fn custom(test: &str) -> TempDir {
    TempDir::new(&format!("starters-{test}"))
}

#[test]
fn every_kind_but_devices_has_a_starter() {
    let mut kinds: Vec<&str> = STARTERS.iter().map(|(kind, _, _)| *kind).collect();
    kinds.sort();
    // device files are captured from what is connected
    let mut want: Vec<&str> = super::super::KINDS
        .into_iter()
        .filter(|kind| *kind != "devices")
        .collect();
    want.sort();
    assert_eq!(kinds, want);
}

fn all() -> usize {
    STARTERS.len() + SCENES.len()
}

#[test]
fn a_fresh_folder_gets_every_starter_once() {
    let dir = custom("fresh");
    let wrote = write(&dir).unwrap();
    assert_eq!(wrote.len(), all());
    for file in &wrote {
        assert!(dir.join(file).is_file(), "{file}");
    }
    assert!(write(&dir).unwrap().is_empty(), "already there");
}

#[test]
fn a_folder_of_the_users_own_gets_the_missing_starters() {
    let dir = custom("own");
    fs::create_dir_all(dir.join("patterns")).unwrap();
    fs::write(dir.join("patterns").join("example.lua"), "return {}").unwrap();
    fs::write(dir.join("night.lua"), "return {}").unwrap();
    let wrote = write(&dir).unwrap();
    assert!(wrote.contains(&"patterns/lick.lua".to_string()));
    assert!(wrote.contains(&"default.lua".to_string()));
    assert_eq!(wrote.len(), all());
    assert_eq!(
        fs::read_to_string(dir.join("patterns").join("example.lua")).unwrap(),
        "return {}"
    );
}

#[test]
fn a_deleted_starter_is_not_written_again() {
    let dir = custom("deleted");
    write(&dir).unwrap();
    fs::remove_file(dir.join("default.lua")).unwrap();
    fs::remove_file(dir.join("tunings").join("a440_12tet.lua")).unwrap();
    assert!(write(&dir).unwrap().is_empty());
    assert!(!dir.join("default.lua").exists());
    assert!(!dir.join("tunings").join("a440_12tet.lua").exists());
}

#[test]
fn an_existing_file_is_never_overwritten() {
    let dir = custom("existing");
    fs::create_dir_all(dir.join("instruments")).unwrap();
    let lead = dir.join("instruments").join("lead.lua");
    fs::write(&lead, "return {}").unwrap();
    fs::write(dir.join("default.lua"), "mine").unwrap();
    let wrote = write(&dir).unwrap();
    assert!(!wrote.contains(&"instruments/lead.lua".to_string()));
    assert!(!wrote.contains(&"default.lua".to_string()));
    assert_eq!(fs::read_to_string(&lead).unwrap(), "return {}");
    assert_eq!(fs::read_to_string(dir.join("default.lua")).unwrap(), "mine");
}

#[test]
fn starter_records_survive_the_built_in_copies() {
    let dir = custom("records");
    write(&dir).unwrap();
    super::super::builtins::write(&dir).unwrap();
    fs::remove_file(dir.join("lick.lua")).unwrap();
    assert!(write(&dir).unwrap().is_empty());
}

#[test]
fn the_starter_default_plays_lead() {
    let dir = custom("default");
    write(&dir).unwrap();
    let warn = super::super::config_defaults().instruments_warn;
    let path = dir.join("default.lua");
    let scene = super::super::load(&path, 48000, Some(&dir), warn).unwrap();
    assert!(scene.clean(), "default.lua raised warnings");
    let labels: Vec<&str> = scene
        .reports
        .iter()
        .map(|(label, _)| label.as_str())
        .collect();
    assert_eq!(labels, ["lead"]);
}
