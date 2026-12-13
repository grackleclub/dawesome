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

#[test]
fn an_empty_folder_gets_its_starter_once() {
    let dir = custom("once");
    assert_eq!(write(&dir).unwrap().len(), STARTERS.len() + 1);
    assert!(dir.join("lick.lua").exists());
    assert!(dir.join("patterns").join("lick.lua").exists());
    assert!(write(&dir).unwrap().is_empty(), "already there");
}

#[test]
fn a_folder_with_a_scene_of_its_own_gets_none() {
    let dir = custom("own");
    fs::create_dir_all(dir.join("instruments")).unwrap();
    fs::write(dir.join("instruments").join("bass.lua"), "return {}").unwrap();
    let wrote = write(&dir).unwrap();
    assert!(!wrote.contains(&"instruments/lead.lua".to_string()));
    assert!(!dir.join("instruments").join("lead.lua").exists());
    // a deleted starter stays deleted while the folder has other scenes
    fs::remove_file(dir.join("tunings").join("a440_12tet.lua")).unwrap();
    fs::write(dir.join("tunings").join("just.lua"), "return {}").unwrap();
    assert!(write(&dir).unwrap().is_empty());
}

#[test]
fn an_older_example_starter_stays_and_gets_no_new_one() {
    let dir = custom("older");
    fs::create_dir_all(dir.join("instruments")).unwrap();
    let old = dir.join("instruments").join("example.lua");
    fs::write(&old, "return synth.instrument({})").unwrap();
    write(&dir).unwrap();
    assert!(old.exists());
    assert!(!dir.join("instruments").join("lead.lua").exists());
    let warn = super::super::config_defaults().instruments_warn;
    let source = "local lead = synth.custom.instruments.example\n\
                  return synth.scene({ play = { synth.sequence({ steps = { lead:note(60) } }) } })";
    super::super::load_in(source, "song.lua", 48000, None, Some(&dir), warn).unwrap();
}

#[test]
fn a_root_with_a_scene_gets_no_starter_scene() {
    let dir = custom("root");
    fs::create_dir_all(&*dir).unwrap();
    // the language server's guide is no scene
    fs::write(dir.join("globals.lua"), "").unwrap();
    assert!(write(&dir).unwrap().contains(&"lick.lua".to_string()));
    fs::remove_file(dir.join("lick.lua")).unwrap();
    fs::write(dir.join("night.lua"), "return {}").unwrap();
    assert!(!write(&dir).unwrap().contains(&"lick.lua".to_string()));
    assert!(!dir.join("lick.lua").exists());
}
