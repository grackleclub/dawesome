use super::*;
use crate::script::tests::TempDir;

/// A home folder synth made, with every stock file.
fn made(test: &str) -> TempDir {
    let dir = TempDir::new(&format!("sync-{test}"));
    home::ready(&dir).unwrap();
    dir
}

const OLD: &str = "return { version = '0.0.1', buffer = { size = 128 } }";

/// `made`, with an out-of-date settings.lua.
fn outdated(test: &str) -> TempDir {
    let dir = made(test);
    std::fs::write(dir.join(SETTINGS), OLD).unwrap();
    dir
}

fn bak(dir: &Path) -> std::path::PathBuf {
    dir.join(BACKUP)
}

#[test]
fn a_missing_home_is_made_with_every_stock_file_and_settings() {
    let dir = TempDir::new("sync-new");
    let home = dir.join("home");
    let synced = sync(&home, false).unwrap();
    assert!(synced.added.contains(&"wave/sine.lua".to_string()));
    assert!(matches!(synced.settings, Settings::Added));
    assert!(home.join(SETTINGS).is_file());
}

#[test]
fn a_missing_stock_file_is_added_and_a_changed_one_kept() {
    let dir = made("stock");
    std::fs::remove_file(dir.join("wave/sine.lua")).unwrap();
    std::fs::write(dir.join("wave/triangle.lua"), "return 1").unwrap();
    let synced = sync(&dir, false).unwrap();
    assert_eq!(synced.added, ["wave/sine.lua"]);
    assert!(dir.join("wave/sine.lua").is_file());
    assert_eq!(
        std::fs::read_to_string(dir.join("wave/triangle.lua")).unwrap(),
        "return 1"
    );
}

#[test]
fn a_current_settings_is_untouched() {
    let dir = made("current");
    sync(&dir, false).unwrap();
    let file = dir.join(SETTINGS);
    let before = std::fs::metadata(&file).unwrap().modified().unwrap();
    let again = sync(&dir, false).unwrap();
    assert_eq!(again.added, Vec::<String>::new());
    assert!(matches!(again.settings, Settings::Current));
    assert_eq!(
        std::fs::metadata(&file).unwrap().modified().unwrap(),
        before
    );
    assert!(!bak(&dir).exists());
}

#[test]
fn an_outdated_settings_is_rewritten_with_its_values() {
    let dir = outdated("outdated");
    let synced = sync(&dir, false).unwrap();
    assert!(
        matches!(&synced.settings, Settings::Rewrote { added } if !added.is_empty()),
        "{:?}",
        synced.settings
    );
    let source = std::fs::read_to_string(dir.join(SETTINGS)).unwrap();
    assert_eq!(config::lacking(&source, "test").unwrap(), None);
    let settings = config::resolved(&source, "test").unwrap();
    assert_eq!(settings.buffer.size, Some(128));
}

#[test]
fn the_replaced_file_is_kept_as_bak() {
    let dir = outdated("bak");
    std::fs::write(bak(&dir), "older").unwrap();
    sync(&dir, false).unwrap();
    assert_eq!(std::fs::read_to_string(bak(&dir)).unwrap(), OLD);
}

#[test]
fn a_key_with_no_option_keeps_settings_as_written() {
    let dir = made("dropped");
    let file = dir.join(SETTINGS);
    let source = "return {\n\tversion = '0.0.1',\n\tqueue = 512,\n}\n";
    std::fs::write(&file, source).unwrap();
    let synced = sync(&dir, false).unwrap();
    let want = [Dropped {
        key: "queue".to_string(),
        line: Some(3),
    }];
    assert!(
        matches!(&synced.settings, Settings::Kept { dropped } if dropped == &want),
        "{:?}",
        synced.settings
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), source);
}

#[test]
fn a_key_is_found_by_its_whole_path() {
    let source = "return {\n\ttui = {\n\t\tpoll = 8, -- fast\n\t},\n\tpoll = 2,\n}\n";
    assert_eq!(key_line(source, "tui.poll"), Some(3));
    assert_eq!(key_line(source, "tui.none"), None);
}

#[test]
fn settings_that_cannot_be_rewritten_are_kept_and_stock_files_still_added() {
    let dir = made("refused");
    std::fs::remove_file(dir.join("wave/sine.lua")).unwrap();
    let file = dir.join(SETTINGS);
    let source = "local k = 3\nreturn { version = '0.0.1', buffer = { fallback = function(n) return k * n end } }\n";
    std::fs::write(&file, source).unwrap();
    let synced = sync(&dir, false).unwrap();
    assert!(
        matches!(
            synced.settings,
            Settings::Refused {
                reason: Refusal::Broken(_)
            }
        ),
        "{:?}",
        synced.settings
    );
    assert_eq!(synced.added, ["wave/sine.lua"]);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), source);
    assert!(!bak(&dir).exists());
}

#[test]
fn a_dry_run_writes_nothing() {
    let dir = outdated("dry");
    std::fs::remove_file(dir.join("wave/sine.lua")).unwrap();
    let synced = sync(&dir, true).unwrap();
    assert_eq!(synced.added, ["wave/sine.lua"]);
    assert!(matches!(synced.settings, Settings::Rewrote { .. }));
    assert!(!dir.join("wave/sine.lua").exists());
    assert_eq!(std::fs::read_to_string(dir.join(SETTINGS)).unwrap(), OLD);
    assert!(!bak(&dir).exists());
}

#[test]
fn a_dry_run_makes_no_home() {
    let dir = TempDir::new("sync-dry-new");
    let home = dir.join("home");
    let synced = sync(&home, true).unwrap();
    assert!(synced.added.contains(&"wave/sine.lua".to_string()));
    assert!(matches!(synced.settings, Settings::Added));
    assert!(!home.exists());
}

#[test]
fn a_failed_write_leaves_no_temp_file() {
    let dir = made("temp");
    // a folder with a file in it cannot be renamed over
    let target = dir.join("full");
    std::fs::create_dir_all(target.join("inside")).unwrap();
    let perms = std::fs::metadata(dir.join("wave/sine.lua"))
        .unwrap()
        .permissions();
    assert!(put(&target, b"text", &perms).is_err());
    assert!(!temp(&target).exists());
}

#[cfg(unix)]
#[test]
fn the_files_mode_is_kept() {
    use std::os::unix::fs::PermissionsExt;
    let dir = outdated("mode");
    let file = dir.join(SETTINGS);
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    sync(&dir, false).unwrap();
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&file), 0o600);
    assert_eq!(mode(&bak(&dir)), 0o600);
}

#[test]
fn a_read_only_settings_is_refused() {
    let dir = outdated("read-only");
    let file = dir.join(SETTINGS);
    let mut perms = std::fs::metadata(&file).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&file, perms).unwrap();
    assert!(matches!(
        sync(&dir, false).unwrap().settings,
        Settings::Refused {
            reason: Refusal::Unwritable
        }
    ));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), OLD);
    assert!(!bak(&dir).exists());
}

#[cfg(unix)]
#[test]
fn a_symlinked_settings_is_rewritten_through_its_link() {
    let dir = made("symlink");
    let real = dir.join("dotfiles-settings.lua");
    std::fs::write(&real, OLD).unwrap();
    let file = dir.join(SETTINGS);
    let _ = std::fs::remove_file(&file);
    std::os::unix::fs::symlink(&real, &file).unwrap();
    assert!(matches!(
        sync(&dir, false).unwrap().settings,
        Settings::Rewrote { .. }
    ));
    assert!(std::fs::symlink_metadata(&file)
        .unwrap()
        .file_type()
        .is_symlink());
    assert_eq!(
        config::lacking(&std::fs::read_to_string(&real).unwrap(), "t").unwrap(),
        None
    );
}

#[test]
fn a_dry_run_on_an_empty_home_names_each_stock_file_once() {
    let dir = TempDir::new("sync-dry-empty");
    let synced = sync(&dir, true).unwrap();
    assert_eq!(synced.added.len(), home::STOCK.len());
}

#[test]
fn a_bak_that_is_a_folder_stops_the_rewrite() {
    let dir = outdated("bak-folder");
    std::fs::create_dir_all(bak(&dir).join("inside")).unwrap();
    assert!(sync(&dir, false).is_err());
    assert_eq!(std::fs::read_to_string(dir.join(SETTINGS)).unwrap(), OLD);
    assert!(!temp(&bak(&dir)).exists());
    assert!(!temp(&dir.join(SETTINGS)).exists());
}

#[cfg(unix)]
#[test]
fn a_read_only_folder_stops_the_rewrite() {
    use std::os::unix::fs::PermissionsExt;
    let dir = outdated("folder-read-only");
    std::fs::set_permissions(&*dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    // root writes anyway
    let probe = std::fs::File::create(dir.join("probe")).is_ok();
    let result = (!probe).then(|| sync(&dir, false));
    std::fs::set_permissions(&*dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    let Some(result) = result else { return };
    assert!(result.is_err());
    assert_eq!(std::fs::read_to_string(dir.join(SETTINGS)).unwrap(), OLD);
    assert!(!bak(&dir).exists());
}
