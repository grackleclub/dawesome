use super::*;
use crate::script::tests::TempDir;

fn home(test: &str) -> TempDir {
    TempDir::new(&format!("home-{test}"))
}

#[test]
fn a_new_folder_gets_every_stock_file() {
    let dir = home("new");
    let wrote = ready(&dir).unwrap();
    assert_eq!(wrote.len(), STOCK.len());
    for &(path, source) in STOCK.iter() {
        assert_eq!(fs::read_to_string(dir.join(path)).unwrap(), source);
    }
    for kind in KINDS {
        assert!(dir.join(kind).is_dir(), "{kind}");
    }
    assert!(ready(&dir).unwrap().is_empty(), "written once");
}

#[test]
fn an_empty_folder_counts_as_new() {
    let dir = home("empty");
    fs::create_dir_all(&dir).unwrap();
    assert_eq!(ready(&dir).unwrap().len(), STOCK.len());
}

#[test]
fn an_existing_folder_gets_no_stock_file() {
    let dir = home("existing");
    fs::create_dir_all(dir.join("waves")).unwrap();
    fs::write(dir.join("waves/sine.lua"), "-- mine").unwrap();
    assert!(ready(&dir).unwrap().is_empty());
    assert_eq!(
        fs::read_to_string(dir.join("waves/sine.lua")).unwrap(),
        "-- mine"
    );
    assert!(!dir.join("instruments").exists());
    assert!(dir.join(META).is_file(), "the index is synth's own");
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
fn meta_is_rewritten_only_when_its_content_would_change() {
    let dir = home("meta");
    ready(&dir).unwrap();
    let path = dir.join(META);
    let written = fs::read_to_string(&path).unwrap();
    assert!(written.starts_with(&format!("---@meta\n{}\n", stamp())));
    assert!(!refresh(&dir).unwrap(), "nothing changed");
    assert_eq!(fs::read_to_string(&path).unwrap(), written);

    fs::write(
        &path,
        written.replace(&stamp(), "-- synth 0.0.1: rewritten by synth"),
    )
    .unwrap();
    assert!(refresh(&dir).unwrap(), "another build wrote it");
    assert_eq!(fs::read_to_string(&path).unwrap(), written);
}

#[test]
fn the_index_has_a_class_per_folder_and_a_line_per_file() {
    let dir = home("index");
    ready(&dir).unwrap();
    fs::write(dir.join("devices/arturia-keystep-32.lua"), "return {}").unwrap();
    fs::create_dir_all(dir.join("instruments/kit")).unwrap();
    fs::write(dir.join("instruments/kit/init.lua"), "return {}").unwrap();
    fs::write(dir.join("scenes/mine.lua"), "return {}").unwrap();
    refresh(&dir).unwrap();
    let meta = fs::read_to_string(dir.join(META)).unwrap();
    let index = &meta[meta.find("-- the files of SYNTH_HOME").unwrap()..];
    assert!(
        index.contains(
            "---@class synth.folder.instruments\n\
             local files_instruments = {}\n\
             files_instruments.kit = require(\"instruments.kit\")\n\
             files_instruments.lead = require(\"instruments.lead\")\n"
        ),
        "{index}"
    );
    assert!(
        index.contains("---@class synth.instrument: synth.folder.instruments\n"),
        "the builder's class inherits its files: {index}"
    );
    assert!(
        index.contains("---@class synth.wave\nsynth.wave = {}\n"),
        "{index}"
    );
    assert!(
        index.contains(
            "synth.device[\"arturia-keystep-32\"] = require(\"devices.arturia-keystep-32\")\n"
        ),
        "{index}"
    );
    assert!(!index.contains("scenes"), "scenes are not values: {index}");
}

#[test]
fn the_index_follows_an_add_a_rename_and_a_delete() {
    let dir = home("index-changes");
    ready(&dir).unwrap();
    let line = |name: &str| format!("synth.wave.{name} = require(\"waves.{name}\")\n");
    let meta = || fs::read_to_string(dir.join(META)).unwrap();

    fs::write(dir.join("waves/buzz.lua"), "return function() return 0 end").unwrap();
    assert!(refresh(&dir).unwrap());
    assert!(meta().contains(&line("buzz")));

    fs::rename(dir.join("waves/buzz.lua"), dir.join("waves/hum.lua")).unwrap();
    assert!(refresh(&dir).unwrap());
    assert!(!meta().contains(&line("buzz")) && meta().contains(&line("hum")));

    fs::remove_file(dir.join("waves/hum.lua")).unwrap();
    assert!(refresh(&dir).unwrap());
    assert!(!meta().contains(&line("hum")));
    assert!(!refresh(&dir).unwrap());
}

#[test]
fn names_come_from_the_folder_or_the_stock_files() {
    let dir = home("names");
    ready(&dir).unwrap();
    fs::remove_file(dir.join("waves/saw.lua")).unwrap();
    assert_eq!(names(Some(&dir), "waves"), ["sine", "square", "triangle"]);
    assert_eq!(names(None, "waves"), ["saw", "sine", "square", "triangle"]);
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

#[test]
fn a_stock_path_takes_its_name_without_lua() {
    assert_eq!(stock_path("waves/triangle"), Some("waves/triangle.lua"));
    assert_eq!(stock_path("waves/triangle.lua"), Some("waves/triangle.lua"));
    assert_eq!(stock_path("README.md"), Some("README.md"));
    assert_eq!(stock_path("waves/none"), None);
}

#[test]
fn missing_lists_every_stock_file_the_folder_lacks() {
    let scratch = home("missing");
    let dir = scratch.join("home");
    assert!(missing(&dir).is_empty(), "no folder yet");
    ready(&dir).unwrap();
    assert!(missing(&dir).is_empty());
    fs::remove_file(dir.join("waves/saw.lua")).unwrap();
    assert_eq!(missing(&dir), ["waves/saw.lua"]);
    let mine = home("missing-mine");
    fs::create_dir_all(&mine).unwrap();
    fs::write(mine.join("settings.lua"), "return {}").unwrap();
    ready(&mine).unwrap();
    assert_eq!(missing(&mine).len(), STOCK.len(), "none were ever written");
}

#[test]
fn restore_writes_a_missing_file_and_asks_before_replacing_one() {
    let dir = home("restore");
    ready(&dir).unwrap();
    let saw = dir.join("waves/saw.lua");
    fs::remove_file(&saw).unwrap();
    let never = || panic!("a missing file is not asked about");
    assert_eq!(
        restore(&dir, "waves/saw.lua", never).unwrap(),
        Some(Restored::Written)
    );
    assert_eq!(
        fs::read_to_string(&saw).unwrap(),
        stock("waves/saw.lua").unwrap()
    );
    assert_eq!(
        restore(&dir, "waves/saw.lua", never).unwrap(),
        None,
        "matches stock"
    );

    fs::write(&saw, "-- mine").unwrap();
    assert_eq!(
        restore(&dir, "waves/saw.lua", || false).unwrap(),
        Some(Restored::Kept)
    );
    assert_eq!(fs::read_to_string(&saw).unwrap(), "-- mine");
    assert_eq!(
        restore(&dir, "waves/saw.lua", || true).unwrap(),
        Some(Restored::Replaced)
    );
    assert_eq!(
        fs::read_to_string(&saw).unwrap(),
        stock("waves/saw.lua").unwrap()
    );
}

#[test]
fn a_change_is_written_once_it_is_seen_twice() {
    let dir = home("debounce");
    ready(&dir).unwrap();
    let mut debounce = Debounce::new(listing(&dir));
    assert!(!debounce.settled(listing(&dir)), "nothing changed");

    fs::write(dir.join("waves/buzz.lua"), "return 0").unwrap();
    assert!(!debounce.settled(listing(&dir)), "first seen");
    assert!(debounce.settled(listing(&dir)), "settled");
    assert!(!debounce.settled(listing(&dir)), "already written");

    fs::rename(dir.join("waves/buzz.lua"), dir.join("waves/hum.lua")).unwrap();
    assert!(!debounce.settled(listing(&dir)));
    // renamed again before it settled: still one rewrite, for the last name
    fs::rename(dir.join("waves/hum.lua"), dir.join("waves/drone.lua")).unwrap();
    assert!(!debounce.settled(listing(&dir)));
    assert!(debounce.settled(listing(&dir)));

    fs::remove_file(dir.join("waves/drone.lua")).unwrap();
    assert!(!debounce.settled(listing(&dir)));
    assert!(debounce.settled(listing(&dir)));
}

#[test]
fn a_watch_rewrites_the_index_while_it_lives() {
    let dir = home("watch");
    ready(&dir).unwrap();
    let path = dir.join(META);
    let line = "files_instruments.bass = require(\"instruments.bass\")\n";
    let watch = Watch::start(dir.to_path_buf(), std::time::Duration::from_millis(20));
    fs::write(dir.join("instruments/bass.lua"), "return 0").unwrap();
    let seen = (0..200).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(10));
        fs::read_to_string(&path).unwrap().contains(line)
    });
    drop(watch);
    assert!(seen, "the index gained bass");
    fs::remove_file(dir.join("instruments/bass.lua")).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(
        fs::read_to_string(&path).unwrap().contains(line),
        "a dropped watch writes nothing"
    );
}

#[test]
fn find_takes_a_home_relative_name_with_or_without_lua() {
    let dir = home("find");
    ready(&dir).unwrap();
    let triangle = dir.join("waves/triangle.lua");
    assert_eq!(find(&dir, Path::new("waves/triangle")).unwrap(), triangle);
    assert_eq!(
        find(&dir, Path::new("waves/triangle.lua")).unwrap(),
        triangle
    );
    assert_eq!(
        find(&dir, Path::new("README.md")).unwrap(),
        dir.join("README.md")
    );
}

#[test]
fn find_names_every_path_it_looked_at() {
    let dir = home("find-none");
    ready(&dir).unwrap();
    let error = find(&dir, Path::new("instruments/nothing")).unwrap_err();
    let want = [
        dir.join("instruments/nothing.lua"),
        dir.join("instruments/nothing"),
    ];
    assert!(
        matches!(error.kind(), crate::script::ErrorKind::NoHomeFile { name, looked }
            if name == "instruments/nothing" && *looked == want),
        "{:?}",
        error.kind()
    );
}
