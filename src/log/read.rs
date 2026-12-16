//! `synth log`: `log.jsonl` interleaved with the OS audio stack's log, one
//! timeline sorted by time. Each OS log is read as JSON lines from a child
//! process; a source that cannot be read is said once, and the rest
//! still show.

use std::io::{self, BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// One line of any source.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// µs since the epoch, written as RFC 3339 UTC
    #[serde(
        serialize_with = "serialize_time",
        deserialize_with = "deserialize_time"
    )]
    pub time: i64,
    /// `ERROR`, `WARN`, `INFO`, `DEBUG`, or `TRACE`, synth's only
    pub level: String,
    pub source: String,
    /// the subject, on synth's own lines: `output.audio`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub message: String,
    pub fields: Map<String, Value>,
}

impl Entry {
    /// What the source column shows: the target on synth's lines, else
    /// the source.
    pub fn name(&self) -> &str {
        self.target.as_deref().unwrap_or(&self.source)
    }
}

fn serialize_time<S: serde::Serializer>(time: &i64, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&timestamp(*time))
}

fn deserialize_time<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
    let text = String::deserialize(deserializer)?;
    parse_time(&text).ok_or_else(|| serde::de::Error::custom("expected RFC 3339"))
}

/// The sources besides `log.jsonl` to leave out. Each is read only where
/// it exists: CoreAudio on macOS, the rest on Linux.
#[derive(Clone, Copy, Debug, Default)]
pub struct Skip {
    /// `pipewire` and `pipewire-pulse`
    pub pipewire: bool,
    pub wireplumber: bool,
    /// the kernel's sound lines
    pub kernel: bool,
    pub coreaudio: bool,
}

/// What `synth log` prints.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// keep reading as each source grows
    pub follow: bool,
    /// µs since the epoch; `None` is the first event in `log.jsonl`
    pub since: Option<i64>,
    /// µs since the epoch; `None` is the last event in `log.jsonl`, or no
    /// end with `follow`
    pub until: Option<i64>,
    pub skip: Skip,
}

/// Passes each entry of `file` and the OS logs `options` names to `out`,
/// oldest first, then with `follow` each new one as it comes, until `out`
/// fails.
pub fn read(
    file: &Path,
    options: &Options,
    mut out: impl FnMut(&Entry) -> io::Result<()>,
) -> io::Result<()> {
    let (lines, end) = super::lines(file)?;
    let mut entries: Vec<Entry> = lines.iter().filter_map(|line| synth(line)).collect();
    let since = options.since.or(entries.iter().map(|e| e.time).min());
    let until = match options.follow {
        true => options.until,
        false => options.until.or(entries.iter().map(|e| e.time).max()),
    };
    // the history ends and following starts here, so neither repeats a line
    let now = options.follow.then(|| micros(SystemTime::now()));
    let history_until = match (until, now) {
        (Some(until), Some(now)) => Some(until.min(now)),
        (until, now) => until.or(now),
    };

    let (tx, rx) = mpsc::channel();
    let mut failed = Vec::new();
    let mut readers = Vec::new();
    for os in os(options.skip, since, history_until, false) {
        match start(&os, tx.clone()) {
            Ok(reader) => readers.push((os.name, reader)),
            Err(why) => {
                super::left_out(os.name, os.program, &why);
                failed.push(os.name);
            }
        }
    }
    drop(tx);
    entries.extend(rx);
    for (name, (_, thread)) in readers {
        if !thread.join().unwrap_or(false) {
            failed.push(name);
        }
    }
    if let Some(now) = now {
        entries.retain(|entry| entry.source == SYNTH || entry.time < now);
    }
    for entry in &merge(entries, since, until) {
        out(entry)?;
    }
    let Some(now) = now else {
        return Ok(());
    };

    let (tx, rx) = mpsc::channel();
    let synth_tx = tx.clone();
    let file = file.to_path_buf();
    std::thread::Builder::new()
        .name("log follow".into())
        .spawn(move || {
            super::tail(&file, end, |line| match synth(line) {
                Some(entry) => synth_tx.send(entry).map_err(io::Error::other),
                None => Ok(()),
            })
        })?;
    let mut children = Vec::new();
    for os in os(options.skip, Some(now), None, true) {
        if failed.contains(&os.name) {
            continue;
        }
        match start(&os, tx.clone()) {
            Ok((child, _)) => children.push(child),
            Err(why) => super::left_out(os.name, os.program, &why),
        }
    }
    drop(tx);
    let followed = rx
        .into_iter()
        .filter(|entry| {
            within(entry.time, since, until) && (entry.source == SYNTH || entry.time >= now)
        })
        .try_for_each(|entry| out(&entry));
    for child in children {
        if let Ok(mut child) = child.lock() {
            let _ = child.kill();
        }
    }
    followed
}

/// `entries` from `since` to `until`, oldest first; at one time, in the
/// order given.
pub fn merge(mut entries: Vec<Entry>, since: Option<i64>, until: Option<i64>) -> Vec<Entry> {
    entries.retain(|entry| within(entry.time, since, until));
    entries.sort_by_key(|entry| entry.time);
    entries
}

fn within(time: i64, since: Option<i64>, until: Option<i64>) -> bool {
    since.is_none_or(|since| time >= since) && until.is_none_or(|until| time <= until)
}

/// The tag on `log.jsonl`'s lines.
pub const SYNTH: &str = "synth";

/// `line` of `log.jsonl`. A span's close reads as its path, outermost
/// first, with `busy` and `idle` times.
pub fn synth(line: &str) -> Option<Entry> {
    let Ok(Value::Object(event)) = serde_json::from_str::<Value>(line) else {
        return None;
    };
    let text = |key: &str| event.get(key).and_then(Value::as_str);
    let time = parse_time(text("timestamp")?)?;
    let mut fields = match event.get("fields") {
        Some(Value::Object(fields)) => fields.clone(),
        _ => Map::new(),
    };
    let mut message = fields
        .shift_remove("message")
        .map(|m| shown(&m))
        .unwrap_or_default();
    if let (Some(path), "close") = (span_path(&event), message.as_str()) {
        message = path;
        fields = fields
            .into_iter()
            .map(|(key, value)| (key.strip_prefix("time.").unwrap_or(&key).to_string(), value))
            .collect();
    }
    Some(Entry {
        time,
        level: text("level")?.to_string(),
        source: SYNTH.to_string(),
        target: text("target").map(str::to_string),
        message,
        fields,
    })
}

/// `outer > inner` for the span an event is in, its parents first.
fn span_path(event: &Map<String, Value>) -> Option<String> {
    let name = |span: &Value| span.get("name").and_then(Value::as_str).map(str::to_string);
    let current = name(event.get("span")?)?;
    let mut path: Vec<String> = event
        .get("spans")
        .and_then(Value::as_array)
        .map(|spans| spans.iter().filter_map(name).collect())
        .unwrap_or_default();
    // some formatters list the current span among its parents
    if path.last() != Some(&current) {
        path.push(current);
    }
    Some(path.join(" > "))
}

/// A string as it is, anything else as JSON.
pub fn shown(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// `line` of `journalctl -o json` from a PipeWire or WirePlumber unit,
/// tagged with the unit's name.
pub fn journal(line: &str) -> Option<Entry> {
    let event = journal_event(line)?;
    let unit = event.get("_SYSTEMD_USER_UNIT").and_then(Value::as_str)?;
    let source = unit.strip_suffix(".service").unwrap_or(unit);
    journal_entry(&event, source)
}

/// `line` of `journalctl -k -o json`, if it is about sound.
pub fn kernel(line: &str) -> Option<Entry> {
    let entry = journal_entry(&journal_event(line)?, "kernel")?;
    KERNEL_SOUND
        .iter()
        .any(|word| entry.message.contains(word))
        .then_some(entry)
}

/// What marks a kernel line as the sound stack's.
const KERNEL_SOUND: [&str; 2] = ["snd", "ALSA"];

fn journal_event(line: &str) -> Option<Map<String, Value>> {
    match serde_json::from_str::<Value>(line) {
        Ok(Value::Object(event)) => Some(event),
        _ => None,
    }
}

fn journal_entry(event: &Map<String, Value>, source: &str) -> Option<Entry> {
    let text = |key: &str| event.get(key).and_then(Value::as_str);
    let message = match event.get("MESSAGE")? {
        Value::String(text) => text.clone(),
        // a message that is not UTF-8 comes as its bytes
        Value::Array(bytes) => {
            let bytes: Vec<u8> = bytes
                .iter()
                .filter_map(|b| b.as_u64())
                .map(|b| b as u8)
                .collect();
            String::from_utf8_lossy(&bytes).into_owned()
        }
        _ => return None,
    };
    // when the line was logged, else when journald received it
    let time = text("_SOURCE_REALTIME_TIMESTAMP").or(text("__REALTIME_TIMESTAMP"))?;
    let mut fields = event.clone();
    fields.shift_remove("MESSAGE");
    Some(Entry {
        time: time.parse().ok()?,
        level: syslog_level(text("PRIORITY").and_then(|p| p.parse().ok()).unwrap_or(6)).to_string(),
        source: source.to_string(),
        target: None,
        message,
        fields,
    })
}

/// A syslog priority, 0 to 7, as a tracing level.
pub fn syslog_level(priority: u8) -> &'static str {
    match priority {
        0..=3 => "ERROR",
        4 => "WARN",
        5 | 6 => "INFO",
        _ => "DEBUG",
    }
}

/// `line` of `log show` or `log stream --style ndjson`; the lines that
/// are not events, as the count `log show` ends with, are none.
pub fn coreaudio(line: &str) -> Option<Entry> {
    let event = journal_event(line)?;
    let text = |key: &str| event.get(key).and_then(Value::as_str);
    let entry = Entry {
        time: parse_time(text("timestamp")?)?,
        level: message_type_level(text("messageType")?).to_string(),
        source: "coreaudio".to_string(),
        target: None,
        message: text("eventMessage")?.to_string(),
        fields: Map::new(),
    };
    let mut fields = event;
    fields.shift_remove("eventMessage");
    Some(Entry { fields, ..entry })
}

/// A macOS log message type as a tracing level.
pub fn message_type_level(kind: &str) -> &'static str {
    match kind {
        "Fault" | "Error" => "ERROR",
        "Debug" => "DEBUG",
        _ => "INFO",
    }
}

/// The tags `skip` leaves on this platform, `synth` first.
pub fn names(skip: Skip) -> Vec<&'static str> {
    let mut names = vec![SYNTH];
    if cfg!(target_os = "linux") {
        if !skip.pipewire {
            names.extend(["pipewire", "pipewire-pulse"]);
        }
        if !skip.wireplumber {
            names.push("wireplumber");
        }
        if !skip.kernel {
            names.push("kernel");
        }
    }
    if cfg!(target_os = "macos") && !skip.coreaudio {
        names.push("coreaudio");
    }
    names
}

/// An OS log, read from a child process.
pub struct Os {
    /// what is left out when it cannot be read
    pub name: &'static str,
    pub program: &'static str,
    pub args: Vec<String>,
    pub parse: fn(&str) -> Option<Entry>,
}

const COREAUDIO: &str = "subsystem == \"com.apple.coreaudio\"";

/// The OS logs this platform has and `skip` keeps, between `since` and
/// `until`, or from `since` on with `follow`.
fn os(skip: Skip, since: Option<i64>, until: Option<i64>, follow: bool) -> Vec<Os> {
    let mut all = Vec::new();
    if cfg!(target_os = "linux") {
        let mut bounds = vec!["-o".to_string(), "json".to_string()];
        if let Some(since) = since {
            bounds.push(format!("--since=@{}", since.div_euclid(1_000_000)));
        }
        if let Some(until) = until {
            bounds.push(format!("--until=@{}", until.div_euclid(1_000_000) + 1));
        }
        if follow {
            bounds.extend(["--follow".to_string(), "--no-tail".to_string()]);
        }
        let mut units = Vec::new();
        if !skip.pipewire {
            units.extend(["pipewire.service", "pipewire-pulse.service"]);
        }
        if !skip.wireplumber {
            units.push("wireplumber.service");
        }
        if !units.is_empty() {
            let mut args = vec!["--user".to_string()];
            for unit in units {
                args.extend(["-u".to_string(), unit.to_string()]);
            }
            args.extend(bounds.iter().cloned());
            all.push(Os {
                name: match (skip.pipewire, skip.wireplumber) {
                    (false, false) => "pipewire and wireplumber",
                    (false, true) => "pipewire",
                    _ => "wireplumber",
                },
                program: "journalctl",
                args,
                parse: journal,
            });
        }
        if !skip.kernel {
            let mut args = vec!["-k".to_string()];
            args.extend(bounds);
            all.push(Os {
                name: "kernel",
                program: "journalctl",
                args,
                parse: kernel,
            });
        }
    }
    if cfg!(target_os = "macos") && !skip.coreaudio {
        let mut args = vec![
            match follow {
                true => "stream",
                false => "show",
            }
            .to_string(),
            "--style".to_string(),
            "ndjson".to_string(),
            "--predicate".to_string(),
            COREAUDIO.to_string(),
        ];
        if !follow {
            if let Some(since) = since {
                args.extend(["--start".to_string(), log_show_time(since)]);
            }
            if let Some(until) = until {
                args.extend(["--end".to_string(), log_show_time(until + 1_000_000)]);
            }
        }
        all.push(Os {
            name: "coreaudio",
            program: "log",
            args,
            parse: coreaudio,
        });
    }
    all
}

/// The child, and the thread sending each entry it prints on `tx`, which
/// ends false when the child failed.
type Reader = (Arc<Mutex<Child>>, std::thread::JoinHandle<bool>);

/// Why an OS log cannot be read.
#[derive(Clone, Debug, PartialEq)]
pub enum Unread {
    /// its program is not installed
    NotFound,
    NotStarted(String),
    NoOutput,
    /// its program exited unsuccessfully, saying `error` last
    Failed {
        status: String,
        error: String,
    },
}

/// Starts `os`, or says why it cannot be read.
pub fn start(os: &Os, tx: Sender<Entry>) -> Result<Reader, Unread> {
    let spawned = Command::new(os.program)
        .args(&os.args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match spawned {
        Ok(child) => child,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(Unread::NotFound);
        }
        Err(e) => return Err(Unread::NotStarted(e.to_string())),
    };
    let (Some(stdout), Some(mut stderr)) = (child.stdout.take(), child.stderr.take()) else {
        let _ = child.kill();
        return Err(Unread::NoOutput);
    };
    let child = Arc::new(Mutex::new(child));
    let (waited, parse, program, name) = (child.clone(), os.parse, os.program, os.name);
    let thread = std::thread::Builder::new()
        .name(format!("log {name}"))
        .spawn(move || {
            // read alongside stdout, so a full stderr pipe never stalls it
            let errors = std::thread::spawn(move || {
                let mut text = String::new();
                let _ = stderr.read_to_string(&mut text);
                text
            });
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if let Some(entry) = parse(&line) {
                    if tx.send(entry).is_err() {
                        return true;
                    }
                }
            }
            let errors = errors.join().unwrap_or_default();
            let status = waited.lock().ok().and_then(|mut child| child.wait().ok());
            match status {
                Some(status) if !status.success() => {
                    let why = errors.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("");
                    let why = Unread::Failed {
                        status: status.to_string(),
                        error: why.to_string(),
                    };
                    super::left_out(name, program, &why);
                    false
                }
                _ => true,
            }
        })
        .map_err(|e| Unread::NotStarted(e.to_string()))?;
    Ok((child, thread))
}

/// `time`, µs since the epoch, as RFC 3339 UTC to the µs.
pub fn timestamp(time: i64) -> String {
    let (days, of_day) = (
        time.div_euclid(86_400_000_000),
        time.rem_euclid(86_400_000_000),
    );
    let (year, month, day) = civil(days);
    let secs = of_day / 1_000_000;
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:06}Z",
        secs / 3600,
        secs / 60 % 60,
        secs % 60,
        of_day % 1_000_000
    )
}

/// `time` as `log show --start` takes it, to the second.
fn log_show_time(time: i64) -> String {
    let stamp = timestamp(time);
    format!("{} {}+0000", &stamp[..10], &stamp[11..19])
}

/// RFC 3339, as `2026-12-15T10:00:00Z` or `2026-12-15 10:00:00.5-0800`,
/// as µs since the epoch. The offset is required.
pub fn parse_time(text: &str) -> Option<i64> {
    let number = |range: std::ops::Range<usize>| -> Option<i64> {
        let digits = text.get(range)?;
        digits
            .bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| digits.parse().ok())?
    };
    let at = |index: usize| text.as_bytes().get(index).copied();
    let dashes = at(4) == Some(b'-') && at(7) == Some(b'-');
    let colons = at(13) == Some(b':') && at(16) == Some(b':');
    if !dashes || !colons || !matches!(at(10), Some(b'T' | b't' | b' ')) {
        return None;
    }
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let mut rest = text.get(19..)?;
    let mut micros = 0;
    if let Some(fraction) = rest.strip_prefix('.') {
        let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return None;
        }
        let shown = &fraction[..digits.min(6)];
        micros = shown.parse::<i64>().ok()? * 10_i64.pow(6 - shown.len() as u32);
        rest = &fraction[digits..];
    }
    let offset = match rest {
        "Z" | "z" => 0,
        _ => {
            let sign = match rest.as_bytes().first()? {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let zone = rest[1..].replace(':', "");
            if zone.len() != 4 || !zone.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let (hours, minutes): (i64, i64) = (zone[..2].parse().ok()?, zone[2..].parse().ok()?);
            sign * (hours * 3600 + minutes * 60)
        }
    };
    let seconds = days(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second - offset;
    Some(seconds * 1_000_000 + micros)
}

fn micros(time: SystemTime) -> i64 {
    match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(since) => since.as_micros() as i64,
        Err(before) => -(before.duration().as_micros() as i64),
    }
}

/// Days since 1970-01-01 of a proleptic Gregorian date.
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let of_era_days = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    era * 146_097 + of_era_days - 719_468
}

/// The date `days` after 1970-01-01.
fn civil(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days - era * 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests;
