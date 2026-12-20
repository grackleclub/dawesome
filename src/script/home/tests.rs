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
    fs::create_dir_all(dir.join("wave")).unwrap();
    fs::write(dir.join("wave/sine.lua"), "-- mine").unwrap();
    assert!(ready(&dir).unwrap().is_empty());
    assert_eq!(
        fs::read_to_string(dir.join("wave/sine.lua")).unwrap(),
        "-- mine"
    );
    assert!(!dir.join("instrument").exists());
    assert!(dir.join(META).is_file(), "the index is dawesome's own");
}

#[test]
fn a_deleted_stock_file_stays_deleted() {
    let dir = home("deleted");
    ready(&dir).unwrap();
    let lead = dir.join("instrument/lead.lua");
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
        written.replace(&stamp(), "-- dawesome 0.0.1: rewritten by dawesome"),
    )
    .unwrap();
    assert!(refresh(&dir).unwrap(), "another build wrote it");
    assert_eq!(fs::read_to_string(&path).unwrap(), written);
}

#[test]
fn the_index_has_a_class_per_folder_and_a_line_per_file() {
    let dir = home("index");
    ready(&dir).unwrap();
    fs::write(dir.join("device/arturia-keystep-32.lua"), "return {}").unwrap();
    fs::create_dir_all(dir.join("instrument/kit")).unwrap();
    fs::write(dir.join("instrument/kit/init.lua"), "return {}").unwrap();
    fs::write(dir.join("scene/mine.lua"), "return {}").unwrap();
    refresh(&dir).unwrap();
    let meta = fs::read_to_string(dir.join(META)).unwrap();
    let index = &meta[meta.find("-- the files of DAWESOME_HOME").unwrap()..];
    assert!(
        index.contains(
            "---@class daw.folder.instrument\n\
             local files_instrument = {}\n\
             files_instrument.kit = require(\"instrument.kit\")\n\
             files_instrument.lead = require(\"instrument.lead\")\n"
        ),
        "{index}"
    );
    assert!(
        index.contains("---@class daw.instrument: daw.folder.instrument\n"),
        "the builder's class inherits its files: {index}"
    );
    assert!(
        index.contains("---@class daw.wave\ndaw.wave = {}\n"),
        "{index}"
    );
    assert!(
        index.contains(
            "daw.device[\"arturia-keystep-32\"] = require(\"device.arturia-keystep-32\")\n"
        ),
        "{index}"
    );
    assert!(
        !index.contains("require(\"scene."),
        "scenes are not values: {index}"
    );
}

#[test]
fn the_index_follows_an_add_a_rename_and_a_delete() {
    let dir = home("index-changes");
    ready(&dir).unwrap();
    let line = |name: &str| format!("daw.wave.{name} = require(\"wave.{name}\")\n");
    let meta = || fs::read_to_string(dir.join(META)).unwrap();

    fs::write(dir.join("wave/buzz.lua"), "return function() return 0 end").unwrap();
    assert!(refresh(&dir).unwrap());
    assert!(meta().contains(&line("buzz")));

    fs::rename(dir.join("wave/buzz.lua"), dir.join("wave/hum.lua")).unwrap();
    assert!(refresh(&dir).unwrap());
    assert!(!meta().contains(&line("buzz")) && meta().contains(&line("hum")));

    fs::remove_file(dir.join("wave/hum.lua")).unwrap();
    assert!(refresh(&dir).unwrap());
    assert!(!meta().contains(&line("hum")));
    assert!(!refresh(&dir).unwrap());
}

#[test]
fn names_come_from_the_folder_or_the_stock_files() {
    let dir = home("names");
    ready(&dir).unwrap();
    fs::remove_file(dir.join("wave/saw.lua")).unwrap();
    assert_eq!(names(Some(&dir), "wave"), ["sine", "square", "triangle"]);
    assert_eq!(names(None, "wave"), ["saw", "sine", "square", "triangle"]);
}

#[test]
fn meta_types_the_global_and_the_settings() {
    let meta = meta().unwrap();
    assert!(
        meta.contains("\n---@type daw\ndaw = module_daw\n"),
        "{meta}"
    );
    assert!(meta.contains("---@class daw.Config"), "{meta}");
    assert!(!meta.contains("require(\"daw"), "every module inlined");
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
    assert_eq!(order.last(), Some(&"daw"));
}

#[test]
fn a_stock_file_in_an_unregistered_folder_is_written() {
    let dir = home("unregistered");
    let wrote = write(&dir, &[("unregistered/deep/file.lua", "return 1")]).unwrap();
    assert_eq!(wrote, ["unregistered/deep/file.lua"]);
    let written = fs::read_to_string(dir.join("unregistered/deep/file.lua")).unwrap();
    assert_eq!(written, "return 1");
}

#[test]
fn stock_is_found_by_path() {
    assert!(stock("wave/sine.lua").is_some());
    assert!(stock("wave/none.lua").is_none());
}

#[test]
fn a_stock_path_takes_its_name_without_lua() {
    assert_eq!(stock_path("wave/triangle"), Some("wave/triangle.lua"));
    assert_eq!(stock_path("wave/triangle.lua"), Some("wave/triangle.lua"));
    assert_eq!(stock_path("README.md"), Some("README.md"));
    assert_eq!(stock_path(".gitignore"), Some(".gitignore"));
    assert_eq!(stock_path("wave/none"), None);
}

#[test]
fn missing_lists_every_stock_file_the_folder_lacks() {
    let scratch = home("missing");
    let dir = scratch.join("home");
    assert!(missing(&dir).is_empty(), "no folder yet");
    ready(&dir).unwrap();
    assert!(missing(&dir).is_empty());
    fs::remove_file(dir.join("wave/saw.lua")).unwrap();
    assert_eq!(missing(&dir), ["wave/saw.lua"]);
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
    let saw = dir.join("wave/saw.lua");
    fs::remove_file(&saw).unwrap();
    let never = || panic!("a missing file is not asked about");
    let mut record = record::Record::default();
    assert_eq!(
        restore(&dir, "wave/saw.lua", &mut record, false, never).unwrap(),
        Some(Restored::Written)
    );
    assert_eq!(
        fs::read_to_string(&saw).unwrap(),
        stock("wave/saw.lua").unwrap()
    );
    assert_eq!(
        restore(&dir, "wave/saw.lua", &mut record, false, never).unwrap(),
        None,
        "matches stock"
    );

    fs::write(&saw, "-- mine").unwrap();
    assert_eq!(
        restore(&dir, "wave/saw.lua", &mut record, false, || false).unwrap(),
        Some(Restored::Kept)
    );
    assert_eq!(fs::read_to_string(&saw).unwrap(), "-- mine");
    assert_eq!(
        restore(&dir, "wave/saw.lua", &mut record, false, || true).unwrap(),
        Some(Restored::Replaced)
    );
    assert_eq!(
        fs::read_to_string(&saw).unwrap(),
        stock("wave/saw.lua").unwrap()
    );
    assert_eq!(fs::read_to_string(backup(&saw)).unwrap(), "-- mine");
    assert_eq!(
        record.get("wave/saw.lua"),
        Some(record::hash(stock("wave/saw.lua").unwrap()).as_str())
    );
}

#[test]
fn a_change_is_written_once_it_is_seen_twice() {
    let dir = home("debounce");
    ready(&dir).unwrap();
    let mut debounce = Debounce::new(listing(&dir));
    assert!(!debounce.settled(listing(&dir)), "nothing changed");

    fs::write(dir.join("wave/buzz.lua"), "return 0").unwrap();
    assert!(!debounce.settled(listing(&dir)), "first seen");
    assert!(debounce.settled(listing(&dir)), "settled");
    assert!(!debounce.settled(listing(&dir)), "already written");

    fs::rename(dir.join("wave/buzz.lua"), dir.join("wave/hum.lua")).unwrap();
    assert!(!debounce.settled(listing(&dir)));
    // renamed again before it settled: still one rewrite, for the last name
    fs::rename(dir.join("wave/hum.lua"), dir.join("wave/drone.lua")).unwrap();
    assert!(!debounce.settled(listing(&dir)));
    assert!(debounce.settled(listing(&dir)));

    fs::remove_file(dir.join("wave/drone.lua")).unwrap();
    assert!(!debounce.settled(listing(&dir)));
    assert!(debounce.settled(listing(&dir)));
}

#[test]
fn a_watch_rewrites_the_index_while_it_lives() {
    let dir = home("watch");
    ready(&dir).unwrap();
    let path = dir.join(META);
    let line = "files_instrument.bass = require(\"instrument.bass\")\n";
    let watch = Watch::start(dir.to_path_buf(), std::time::Duration::from_millis(20));
    fs::write(dir.join("instrument/bass.lua"), "return 0").unwrap();
    let seen = (0..200).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(10));
        fs::read_to_string(&path).unwrap().contains(line)
    });
    drop(watch);
    assert!(seen, "the index gained bass");
    fs::remove_file(dir.join("instrument/bass.lua")).unwrap();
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
    let triangle = dir.join("wave/triangle.lua");
    assert_eq!(find(&dir, Path::new("wave/triangle")).unwrap(), triangle);
    assert_eq!(
        find(&dir, Path::new("wave/triangle.lua")).unwrap(),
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
    let error = find(&dir, Path::new("instrument/nothing")).unwrap_err();
    let want = [dir.join("instrument/nothing.lua")];
    assert!(
        matches!(error.kind(), crate::script::ErrorKind::NoHomeFile { name, looked, .. }
            if name == "instrument/nothing" && *looked == want),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_name_is_one_path() {
    assert_eq!(candidate("foo/bar"), "foo/bar.lua");
    assert_eq!(candidate("scene/lick.lua"), "scene/lick.lua");
    assert_eq!(candidate("README.md"), "README.md");
    assert_eq!(candidate(".gitignore"), ".gitignore");
    assert_eq!(candidate(".luarc.json"), ".luarc.json");
    assert_eq!(candidate("wave\\triangle"), "wave/triangle.lua");
}

#[test]
fn find_takes_a_name_as_given_or_with_lua() {
    let dir = home("find-each");
    ready(&dir).unwrap();
    fs::write(dir.join(".luarc.json"), "{}").unwrap();
    for (name, path) in [
        ("README.md", "README.md"),
        (".gitignore", ".gitignore"),
        (".luarc.json", ".luarc.json"),
        ("wave/triangle", "wave/triangle.lua"),
        ("scene/lick.lua", "scene/lick.lua"),
    ] {
        assert_eq!(
            find(&dir, Path::new(name)).unwrap(),
            dir.join(path),
            "{name}"
        );
    }
    let error = find(&dir, Path::new("wave/triangle.txt")).unwrap_err();
    assert!(
        matches!(error.kind(), crate::script::ErrorKind::NoHomeFile { looked, .. }
            if *looked == [dir.join("wave/triangle.txt")]),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_new_folder_records_every_stock_file() {
    let dir = home("record");
    ready(&dir).unwrap();
    let record = record::Record::read(&dir).unwrap().unwrap();
    for &(path, source) in STOCK.iter() {
        assert_eq!(
            record.get(path),
            Some(record::hash(source).as_str()),
            "{path}"
        );
    }
}

#[test]
fn an_existing_folder_gets_no_record() {
    let dir = home("no-record");
    fs::create_dir_all(dir.join("wave")).unwrap();
    fs::write(dir.join("wave/sine.lua"), "-- mine").unwrap();
    ready(&dir).unwrap();
    assert!(record::Record::read(&dir).unwrap().is_none());
}

#[test]
fn a_record_reads_back_as_written() {
    let dir = home("record-round");
    fs::create_dir_all(&*dir).unwrap();
    let mut record = record::Record::default();
    record.set("wave/a.lua", "return 1");
    record.set("b.lua", "return 2");
    record.write(&dir).unwrap();
    assert_eq!(record::Record::read(&dir).unwrap(), Some(record));
}
