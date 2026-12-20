use super::*;
use crate::script::home::record::{self, Record};
use crate::script::tests::TempDir;

const OLD: &str = "return 1\n";
const NEW: &str = "return 2\n";
const MINE: &str = "-- mine\n";

fn synced(dir: &Path, stock: &[(&str, &str)]) -> Stocked {
    sync(dir, stock, false).unwrap()
}

fn read(dir: &Path, path: &str) -> String {
    std::fs::read_to_string(dir.join(path)).unwrap()
}

fn recorded(dir: &Path, path: &str) -> Option<String> {
    let record = Record::read(dir).unwrap().unwrap_or_default();
    record.get(path).map(str::to_string)
}

fn kept(path: &str, reason: Reason) -> Kept {
    Kept {
        path: path.to_string(),
        reason,
    }
}

#[test]
fn an_unchanged_file_is_replaced_when_stock_changes() {
    let dir = TempDir::new("stock-replace");
    assert_eq!(synced(&dir, &[("wave/a.lua", OLD)]).added, ["wave/a.lua"]);
    assert_eq!(recorded(&dir, "wave/a.lua"), Some(record::hash(OLD)));

    let again = synced(&dir, &[("wave/a.lua", NEW)]);
    assert_eq!(again.replaced, ["wave/a.lua"]);
    assert_eq!(again.kept, []);
    assert_eq!(read(&dir, "wave/a.lua"), NEW);
    assert_eq!(recorded(&dir, "wave/a.lua"), Some(record::hash(NEW)));
}

#[test]
fn an_unchanged_file_stock_drops_is_removed() {
    let dir = TempDir::new("stock-remove");
    synced(&dir, &[("wave/a.lua", OLD), ("wave/b.lua", OLD)]);
    let again = synced(&dir, &[("wave/a.lua", OLD)]);
    assert_eq!(again.removed, ["wave/b.lua"]);
    assert!(!dir.join("wave/b.lua").exists());
    assert_eq!(recorded(&dir, "wave/b.lua"), None);
    assert_eq!(read(&dir, "wave/a.lua"), OLD);
}

#[test]
fn an_edited_file_is_kept_and_warned_of_once_per_stock_change() {
    let dir = TempDir::new("stock-edited");
    synced(&dir, &[("wave/a.lua", OLD)]);
    std::fs::write(dir.join("wave/a.lua"), MINE).unwrap();

    let unchanged = synced(&dir, &[("wave/a.lua", OLD)]);
    assert_eq!(unchanged.kept, [], "stock did not change");

    let changed = synced(&dir, &[("wave/a.lua", NEW)]);
    assert_eq!(changed.kept, [kept("wave/a.lua", Reason::Edited)]);
    assert_eq!(changed.replaced, Vec::<String>::new());
    assert_eq!(read(&dir, "wave/a.lua"), MINE);

    let again = synced(&dir, &[("wave/a.lua", NEW)]);
    assert_eq!(again.kept, []);
    assert_eq!(read(&dir, "wave/a.lua"), MINE);
}

#[test]
fn an_edited_file_stock_drops_is_kept_and_becomes_the_users() {
    let dir = TempDir::new("stock-dropped");
    synced(&dir, &[("wave/a.lua", OLD)]);
    std::fs::write(dir.join("wave/a.lua"), MINE).unwrap();

    let dropped = synced(&dir, &[]);
    assert_eq!(dropped.kept, [kept("wave/a.lua", Reason::Dropped)]);
    assert_eq!(dropped.removed, Vec::<String>::new());
    assert_eq!(read(&dir, "wave/a.lua"), MINE);
    assert_eq!(recorded(&dir, "wave/a.lua"), None);

    assert_eq!(synced(&dir, &[]).kept, []);
}

#[test]
fn an_unrecorded_file_is_never_touched() {
    let dir = TempDir::new("stock-unrecorded");
    synced(&dir, &[("wave/a.lua", OLD)]);
    std::fs::write(dir.join("wave/b.lua"), MINE).unwrap();

    let stock = [("wave/a.lua", OLD), ("wave/b.lua", NEW)];
    let again = synced(&dir, &stock);
    assert_eq!(again.added, Vec::<String>::new());
    assert_eq!(again.replaced, Vec::<String>::new());
    assert_eq!(again.kept, []);
    assert_eq!(read(&dir, "wave/b.lua"), MINE);
    assert_eq!(recorded(&dir, "wave/b.lua"), None);

    synced(&dir, &[]);
    assert_eq!(read(&dir, "wave/b.lua"), MINE, "nor removed");
}

#[test]
fn a_home_with_no_record_records_only_files_that_match_stock() {
    let dir = TempDir::new("stock-no-record");
    std::fs::create_dir_all(dir.join("wave")).unwrap();
    std::fs::write(dir.join("wave/a.lua"), OLD).unwrap();
    std::fs::write(dir.join("wave/b.lua"), MINE).unwrap();
    assert!(Record::read(&dir).unwrap().is_none());

    let stock = [("wave/a.lua", OLD), ("wave/b.lua", OLD)];
    let first = synced(&dir, &stock);
    assert_eq!(first.kept, [kept("wave/b.lua", Reason::Unrecorded)]);
    assert_eq!(first.added, Vec::<String>::new());
    assert_eq!(recorded(&dir, "wave/a.lua"), Some(record::hash(OLD)));
    assert_eq!(recorded(&dir, "wave/b.lua"), None);
    assert_eq!(read(&dir, "wave/b.lua"), MINE);

    let next = synced(&dir, &[("wave/a.lua", NEW), ("wave/b.lua", NEW)]);
    assert_eq!(next.replaced, ["wave/a.lua"]);
    assert_eq!(next.kept, [], "warned of once, on the first sync");
    assert_eq!(read(&dir, "wave/b.lua"), MINE);
}

#[test]
fn a_dry_run_writes_nothing() {
    let dir = TempDir::new("stock-dry");
    synced(&dir, &[("wave/a.lua", OLD), ("wave/b.lua", OLD)]);
    let before = std::fs::read(dir.join(record::RECORD)).unwrap();

    let stock = [("wave/a.lua", NEW), ("wave/c.lua", NEW)];
    let dry = sync(&dir, &stock, true).unwrap();
    assert_eq!(dry.added, ["wave/c.lua"]);
    assert_eq!(dry.replaced, ["wave/a.lua"]);
    assert_eq!(dry.removed, ["wave/b.lua"]);
    assert_eq!(read(&dir, "wave/a.lua"), OLD);
    assert_eq!(read(&dir, "wave/b.lua"), OLD);
    assert!(!dir.join("wave/c.lua").exists());
    assert_eq!(std::fs::read(dir.join(record::RECORD)).unwrap(), before);
}

#[test]
fn a_dry_run_on_a_home_with_no_record_writes_none() {
    let dir = TempDir::new("stock-dry-no-record");
    std::fs::create_dir_all(dir.join("wave")).unwrap();
    std::fs::write(dir.join("wave/a.lua"), OLD).unwrap();
    sync(&dir, &[("wave/a.lua", OLD)], true).unwrap();
    assert!(Record::read(&dir).unwrap().is_none());
}

#[test]
fn a_recorded_path_outside_the_home_is_ignored() {
    let temp = TempDir::new("stock-outside");
    let dir = temp.join("home");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(temp.join("theirs.lua"), OLD).unwrap();
    let line = format!("{}  ../theirs.lua\n", record::hash(OLD));
    std::fs::write(dir.join(record::RECORD), line).unwrap();

    let synced = synced(&dir, &[]);
    assert_eq!(synced.removed, Vec::<String>::new());
    assert!(temp.join("theirs.lua").is_file());
}

#[cfg(unix)]
#[test]
fn a_link_is_never_replaced() {
    let dir = TempDir::new("stock-link");
    synced(&dir, &[("wave/a.lua", OLD)]);
    std::fs::write(dir.join("target.lua"), OLD).unwrap();
    std::fs::remove_file(dir.join("wave/a.lua")).unwrap();
    std::os::unix::fs::symlink(dir.join("target.lua"), dir.join("wave/a.lua")).unwrap();

    let again = synced(&dir, &[("wave/a.lua", NEW)]);
    assert_eq!(again.replaced, Vec::<String>::new());
    assert_eq!(read(&dir, "target.lua"), OLD);
}
