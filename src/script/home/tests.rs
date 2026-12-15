use super::*;
use crate::script::tests::TempDir;

fn home(test: &str) -> TempDir {
    TempDir::new(&format!("home-{test}"))
}

#[test]
fn every_stock_file_is_written_once() {
    let dir = home("once");
    let wrote = ready(&dir).unwrap();
    assert_eq!(wrote.len(), STOCK.len());
    for (path, source) in STOCK {
        assert_eq!(fs::read_to_string(dir.join(path)).unwrap(), source);
    }
    for kind in KINDS {
        assert!(dir.join(kind).is_dir(), "{kind}");
    }
    assert!(ready(&dir).unwrap().is_empty(), "already written");
}

#[test]
fn a_deleted_stock_file_stays_deleted() {
    let dir = home("deleted");
    ready(&dir).unwrap();
    let lead = dir.join("instruments/lead.lua");
    fs::remove_file(&lead).unwrap();
    assert!(ready(&dir).unwrap().is_empty());
    assert!(!lead.exists());
}

#[test]
fn a_file_already_there_is_kept_and_recorded() {
    let dir = home("kept");
    fs::create_dir_all(dir.join("waves")).unwrap();
    fs::write(dir.join("waves/sine.lua"), "-- mine").unwrap();
    let wrote = ready(&dir).unwrap();
    assert!(!wrote.contains(&"waves/sine.lua".to_string()));
    assert_eq!(
        fs::read_to_string(dir.join("waves/sine.lua")).unwrap(),
        "-- mine"
    );
    let record = fs::read_to_string(dir.join(STOCK_RECORD)).unwrap();
    assert!(record.lines().any(|line| line == "waves/sine.lua"));
}

#[test]
fn meta_is_rewritten_only_for_another_build() {
    let dir = home("meta");
    ready(&dir).unwrap();
    let path = dir.join(META);
    let written = fs::read_to_string(&path).unwrap();
    assert!(written.starts_with(&format!("---@meta\n{}\n", stamp())));
    fs::write(&path, format!("---@meta\n{}\n-- mine", stamp())).unwrap();
    ready(&dir).unwrap();
    assert!(fs::read_to_string(&path).unwrap().ends_with("-- mine"));
    fs::write(&path, "---@meta\n-- synth 0.0.1: rewritten by synth\n").unwrap();
    ready(&dir).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), written);
}

#[test]
fn meta_types_the_global_and_the_settings() {
    let meta = meta().unwrap();
    assert!(
        meta.contains("\n---@type synth\nsynth = module_synth\n"),
        "{meta}"
    );
    assert!(meta.contains("---@class synth.Config"), "{meta}");
    assert!(!meta.contains("require(\"synth"), "every module inlined");
}

#[test]
fn each_module_comes_after_what_it_requires() {
    let order = ordered();
    assert_eq!(order.len(), MODULES.len());
    for (at, name) in order.iter().enumerate() {
        let source = MODULES.iter().find(|(m, _)| m == name).unwrap().1;
        for dep in required(source) {
            if let Some(dep_at) = order.iter().position(|m| *m == dep) {
                assert!(dep_at < at, "{name} before {dep}");
            }
        }
    }
    assert_eq!(order.last(), Some(&"synth"));
}

#[test]
fn stock_is_found_by_path() {
    assert!(stock("waves/sine.lua").is_some());
    assert!(stock("waves/none.lua").is_none());
}
