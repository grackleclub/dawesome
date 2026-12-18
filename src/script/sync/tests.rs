use super::*;
use crate::script::tests::TempDir;

/// A home folder synth made, with every stock file.
fn made(test: &str) -> TempDir {
    let dir = TempDir::new(&format!("sync-{test}"));
    home::ready(&dir).unwrap();
    dir
}

#[test]
fn a_missing_home_is_made_with_every_stock_file_and_settings() {
    let dir = TempDir::new("sync-new");
    let home = dir.join("home");
    let synced = sync(&home).unwrap();
    assert!(synced.added.contains(&"wave/sine.lua".to_string()));
    assert_eq!(synced.settings, Settings::Added);
    assert!(home.join(SETTINGS).is_file());
}

#[test]
fn a_missing_stock_file_is_added_and_a_changed_one_kept() {
    let dir = made("stock");
    std::fs::remove_file(dir.join("wave/sine.lua")).unwrap();
    std::fs::write(dir.join("wave/triangle.lua"), "return 1").unwrap();
    let synced = sync(&dir).unwrap();
    assert_eq!(synced.added, ["wave/sine.lua"]);
    assert!(dir.join("wave/sine.lua").is_file());
    assert_eq!(
        std::fs::read_to_string(dir.join("wave/triangle.lua")).unwrap(),
        "return 1"
    );
}

#[test]
fn a_current_home_is_left_alone() {
    let dir = made("current");
    sync(&dir).unwrap();
    let again = sync(&dir).unwrap();
    assert_eq!(again.added, Vec::<String>::new());
    assert_eq!(again.settings, Settings::Current);
}

#[test]
fn an_outdated_settings_gains_options_and_keeps_its_values() {
    let dir = made("outdated");
    let file = dir.join(SETTINGS);
    std::fs::write(
        &file,
        "return { version = '0.0.1', buffer = { size = 128 } }",
    )
    .unwrap();
    let synced = sync(&dir).unwrap();
    assert_eq!(synced.settings, Settings::Updated);
    let source = std::fs::read_to_string(&file).unwrap();
    assert_eq!(config::lacking(&source, "test").unwrap(), None);
    let settings = config::resolved(&source, "test").unwrap();
    assert_eq!(settings.buffer.size, Some(128));
}

#[test]
fn a_key_the_rebuild_would_drop_keeps_settings_as_written() {
    let dir = made("dropped");
    let file = dir.join(SETTINGS);
    let source = "return {\n\tversion = '0.0.1',\n\tqueue = 512,\n}\n";
    std::fs::write(&file, source).unwrap();
    let synced = sync(&dir).unwrap();
    assert_eq!(
        synced.settings,
        Settings::Kept {
            dropped: vec![Dropped {
                key: "queue".to_string(),
                line: Some(3),
            }]
        }
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), source);
}

#[test]
fn a_key_is_found_by_its_whole_path() {
    let source =
        "return {\n\ttui = {\n\t\tpoll = 8, -- fast\n\t},\n\tname = \"a--b\", poll = 2,\n}\n";
    assert_eq!(config::key_line(source, "tui.poll"), Some(3));
    assert_eq!(config::key_line(source, "poll"), Some(5));
    assert_eq!(config::key_line(source, "tui.none"), None);
}

#[test]
fn a_function_value_survives_sync() {
    let dir = made("function");
    let file = dir.join(SETTINGS);
    let source = "local f = function(n) return 3 * n end\nreturn { version = '0.0.1', buffer = { fallback = f } }\n";
    std::fs::write(&file, source).unwrap();
    assert_eq!(sync(&dir).unwrap().settings, Settings::Updated);
    let patched = std::fs::read_to_string(&file).unwrap();
    assert!(
        patched.starts_with("local f = function(n) return 3 * n end\n"),
        "{patched}"
    );
}

#[test]
fn settings_that_cannot_be_patched_are_kept_and_stock_files_still_added() {
    let dir = made("unpatchable");
    std::fs::remove_file(dir.join("wave/sine.lua")).unwrap();
    let file = dir.join(SETTINGS);
    let source = "local t = { version = '0.0.1' }\nreturn t\n";
    std::fs::write(&file, source).unwrap();
    let synced = sync(&dir).unwrap();
    assert!(
        matches!(synced.settings, Settings::Unbuilt { .. }),
        "{:?}",
        synced.settings
    );
    assert_eq!(synced.added, ["wave/sine.lua"]);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), source);
}

#[cfg(unix)]
#[test]
fn a_symlinked_settings_is_updated_through_its_link() {
    let dir = made("symlink");
    let real = dir.join("dotfiles-settings.lua");
    std::fs::write(
        &real,
        "return { version = '0.0.1', buffer = { size = 128 } }",
    )
    .unwrap();
    let file = dir.join(SETTINGS);
    let _ = std::fs::remove_file(&file);
    std::os::unix::fs::symlink(&real, &file).unwrap();
    assert_eq!(sync(&dir).unwrap().settings, Settings::Updated);
    assert!(std::fs::symlink_metadata(&file)
        .unwrap()
        .file_type()
        .is_symlink());
    assert_eq!(
        config::lacking(&std::fs::read_to_string(&real).unwrap(), "t").unwrap(),
        None
    );
}
