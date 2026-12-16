use super::*;
use std::io::Write;

fn scratch(test: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("synth-log-{test}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir.join("log.jsonl")
}

/// Keeps everything: nothing is full or old enough.
const ALL: Keep = Keep {
    size: u64::MAX,
    age: Duration::MAX,
    strict: false,
};

fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

/// A rotated file beside `path`, holding `text`, last written at `seconds`.
fn rotated_at(path: &Path, seconds: u64, text: &str) -> PathBuf {
    let file = rotated_name(path, at(seconds)).unwrap();
    fs::write(&file, text).unwrap();
    File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(at(seconds))
        .unwrap();
    file
}

fn names(path: &Path) -> Vec<String> {
    rotated(path)
        .iter()
        .map(|file| file.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn a_session_appends() {
    let path = scratch("appends");
    fs::write(&path, "one\n").unwrap();
    writeln!(open(&path, &ALL).unwrap(), "two").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "one\ntwo\n");
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn a_missing_log_is_created() {
    let path = scratch("missing");
    open(&path, &ALL).unwrap();
    assert!(path.exists());
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn a_full_log_is_renamed_aside_and_a_fresh_one_started() {
    let path = scratch("rotates");
    fs::write(&path, "first\nsecond\n").unwrap();
    let keep = Keep { size: 13, ..ALL };
    open_at(&path, &keep, at(1)).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "");
    assert_eq!(names(&path), ["log.0000000001000.jsonl"]);
    let aside = path.with_file_name("log.0000000001000.jsonl");
    assert_eq!(fs::read_to_string(aside).unwrap(), "first\nsecond\n");
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn a_log_below_its_size_is_not_rotated() {
    let path = scratch("below");
    fs::write(&path, "first\nsecond\n").unwrap();
    let keep = Keep { size: 14, ..ALL };
    open_at(&path, &keep, at(1)).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "first\nsecond\n");
    assert!(rotated(&path).is_empty());
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn a_rotation_whose_name_is_taken_waits_for_the_next_start() {
    let path = scratch("taken");
    fs::write(&path, "new\n").unwrap();
    let taken = rotated_at(&path, 1, "old\n");
    let keep = Keep { size: 1, ..ALL };
    open_at(&path, &keep, at(1)).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "new\n");
    assert_eq!(fs::read_to_string(&taken).unwrap(), "old\n");
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

/// Three rotated files of 4 bytes beside an empty log, written at
/// `seconds`, then pruned at `now` with `keep`; the names left.
fn pruned(test: &str, seconds: [u64; 3], now: u64, keep: Keep) -> Vec<String> {
    let path = scratch(test);
    fs::write(&path, "").unwrap();
    for second in seconds {
        rotated_at(&path, second, "abc\n");
    }
    open_at(&path, &keep, at(now)).unwrap();
    let left = names(&path);
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
    left
}

const HOUR: u64 = 3600;

#[test]
fn lenient_pruning_removes_only_what_is_past_both_bounds() {
    let keep = Keep {
        size: 4,
        age: Duration::from_secs(2 * HOUR),
        strict: false,
    };
    // all three are past the size; only the oldest is also past the age
    let left = pruned("lenient", [0, HOUR, 2 * HOUR], 3 * HOUR, keep);
    assert_eq!(left, ["log.0000003600000.jsonl", "log.0000007200000.jsonl"]);
}

#[test]
fn lenient_pruning_keeps_an_old_log_within_its_size() {
    let keep = Keep {
        size: 12,
        age: Duration::from_secs(HOUR),
        strict: false,
    };
    assert_eq!(pruned("lenient-small", [0, 1, 2], 3 * HOUR, keep).len(), 3);
}

#[test]
fn strict_pruning_removes_what_is_past_the_age() {
    let keep = Keep {
        size: u64::MAX,
        age: Duration::from_secs(2 * HOUR),
        strict: true,
    };
    let left = pruned("strict-age", [0, HOUR, 2 * HOUR], 3 * HOUR, keep);
    assert_eq!(left, ["log.0000003600000.jsonl", "log.0000007200000.jsonl"]);
}

#[test]
fn strict_pruning_removes_the_oldest_past_the_size() {
    let keep = Keep {
        size: 4,
        age: Duration::MAX,
        strict: true,
    };
    assert_eq!(
        pruned("strict-size", [1, 2, 3], 4, keep),
        ["log.0000000003000.jsonl"]
    );
}

#[test]
fn the_reader_passes_the_rotated_files_oldest_first_then_the_log() {
    let path = scratch("history");
    rotated_at(&path, 2, "second\n");
    rotated_at(&path, 1, "first\n");
    fs::write(&path, "third\nfour").unwrap();
    // other files in the folder are not the log's
    fs::write(path.with_file_name("log.old.jsonl"), "no\n").unwrap();
    let (lines, end) = lines(&path).unwrap();
    assert_eq!(lines, ["first", "second", "third"]);
    assert_eq!(end, 6, "a line still being written is the tail's");
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn the_tail_starts_where_the_reader_ended() {
    let path = scratch("tail");
    fs::write(&path, "seen\nnew\n").unwrap();
    let mut got = Vec::new();
    let stopped = tail(&path, 5, |line| {
        got.push(line.to_string());
        Err(io::Error::other("enough"))
    });
    assert!(stopped.is_err());
    assert_eq!(got, ["new"]);
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn a_source_left_out_warns() {
    let event = Event::LeftOut {
        source: "pipewire",
        program: "journalctl",
        why: read::Unread::NotFound,
    };
    assert_eq!(event.level(), tracing::Level::WARN);
}
