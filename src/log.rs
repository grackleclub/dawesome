//! `log.jsonl` and its live copy. Every session appends to the file, and
//! each start rotates a full one aside and prunes old ones; a socket
//! carries each event to whoever is connected; and the reader behind
//! `synth log` follows either.
//!
//! The file is the record; the socket is a view of it that never holds up
//! the writer. A reader that falls behind loses events, never the lines
//! it does get.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use tracing_subscriber::fmt::MakeWriter;

pub mod queue;

/// The target of notices a command raises for the person running it,
/// which reach stderr from every command and the log when one is open.
pub const CLI: &str = "synth::cli";

/// The JSON layer the file and the socket get, writing to `writer`.
pub fn layer<S, W>(writer: W) -> impl tracing_subscriber::Layer<S>
where
    S: tracing::Subscriber + for<'span> tracing_subscriber::registry::LookupSpan<'span>,
    W: for<'w> MakeWriter<'w> + Send + Sync + 'static,
{
    tracing_subscriber::fmt::layer()
        .json()
        .with_writer(writer)
        .with_span_events(tracing_subscriber::fmt::format::FmtSpan::CLOSE)
}

/// How much of the log is kept: `log` in `settings.lua`.
#[derive(Clone, Copy, Debug)]
pub struct Keep {
    /// bytes kept, the current file included; the current file rotates
    /// once it alone reaches this
    pub size: u64,
    /// how long a rotated file is kept after its last write
    pub age: Duration,
    /// true: a rotated file goes once past either bound; false: only once
    /// past both
    pub strict: bool,
}

/// Open `path` to append, first rotating it when full and pruning the
/// rotated files `keep` no longer holds.
pub fn open(path: &Path, keep: &Keep) -> io::Result<File> {
    open_at(path, keep, SystemTime::now())
}

fn open_at(path: &Path, keep: &Keep, now: SystemTime) -> io::Result<File> {
    rotate(path, keep.size, now);
    prune(path, keep, now);
    OpenOptions::new().create(true).append(true).open(path)
}

/// Renames a full `path` aside, so a process still writing it loses
/// nothing. A rename that fails, as on Windows while another synth has the
/// file open, or whose name is taken, waits for the next start.
fn rotate(path: &Path, size: u64, now: SystemTime) {
    let Ok(meta) = fs::metadata(path) else {
        return;
    };
    if meta.len() == 0 || meta.len() < size {
        return;
    }
    let Some(aside) = rotated_name(path, now) else {
        return;
    };
    if !aside.exists() {
        let _ = fs::rename(path, aside);
    }
}

/// `log.<ms>.jsonl` beside `log.jsonl`, the ms since the epoch padded so
/// names sort by time.
fn rotated_name(path: &Path, now: SystemTime) -> Option<PathBuf> {
    let ms = now.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_millis();
    let (stem, ext) = (path.file_stem()?, path.extension()?);
    let name = format!("{}.{ms:013}.{}", stem.to_str()?, ext.to_str()?);
    Some(path.with_file_name(name))
}

/// The files `path` was rotated to, oldest first.
pub fn rotated(path: &Path) -> Vec<PathBuf> {
    let (Some(dir), Some(stem), Some(ext)) = (
        path.parent(),
        path.file_stem().and_then(|s| s.to_str()),
        path.extension().and_then(|s| s.to_str()),
    ) else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let (prefix, suffix) = (format!("{stem}."), format!(".{ext}"));
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|file| {
            file.file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_prefix(&prefix))
                .and_then(|rest| rest.strip_suffix(&suffix))
                .is_some_and(|ms| !ms.is_empty() && ms.bytes().all(|b| b.is_ascii_digit()))
        })
        .collect();
    files.sort();
    files
}

/// Removes rotated files, oldest first, that `keep` no longer holds. A
/// file that cannot be removed now is tried again at the next start.
fn prune(path: &Path, keep: &Keep, now: SystemTime) {
    let files: Vec<(PathBuf, fs::Metadata)> = rotated(path)
        .into_iter()
        .filter_map(|file| fs::metadata(&file).ok().map(|meta| (file, meta)))
        .collect();
    let current = fs::metadata(path).map_or(0, |meta| meta.len());
    let mut total = current + files.iter().map(|(_, meta)| meta.len()).sum::<u64>();
    for (file, meta) in files {
        let old = meta
            .modified()
            .ok()
            .and_then(|written| now.duration_since(written).ok())
            .is_some_and(|age| age > keep.age);
        let big = total > keep.size;
        let pruned = match keep.strict {
            true => old || big,
            false => old && big,
        };
        if pruned && fs::remove_file(&file).is_ok() {
            total -= meta.len();
        }
    }
}

/// How often [`follow`] looks for more of the file.
const POLL: Duration = Duration::from_millis(250);
/// One connected reader, with the rest of a line it had no room for.
struct Reader {
    stream: Box<dyn Write + Send>,
    pending: Vec<u8>,
}

impl Reader {
    /// Sends what is pending, then `line` if that went out whole; drops
    /// `line` when the reader is behind. An error means the reader is gone.
    fn send(&mut self, line: &[u8]) -> io::Result<()> {
        let sent = some(&mut self.stream, &self.pending)?;
        self.pending.drain(..sent);
        if !self.pending.is_empty() {
            return Ok(());
        }
        let sent = some(&mut self.stream, line)?;
        if sent > 0 {
            self.pending.extend_from_slice(&line[sent..]);
        }
        Ok(())
    }
}

/// As much of `buf` as `stream` takes now; 0 when it would block.
fn some(stream: &mut dyn Write, buf: &[u8]) -> io::Result<usize> {
    if buf.is_empty() {
        return Ok(0);
    }
    match stream.write(buf) {
        Ok(0) => Err(io::ErrorKind::WriteZero.into()),
        Ok(sent) => Ok(sent),
        Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(0),
        Err(e) if e.kind() == io::ErrorKind::Interrupted => Ok(0),
        Err(e) => Err(e),
    }
}

/// Fans each event out to the connected readers, as a tracing writer.
/// Clones share one set of readers.
#[derive(Clone, Default)]
pub struct Socket {
    readers: Arc<Mutex<Vec<Reader>>>,
}

impl Socket {
    /// Adds a reader. `stream` must not block, or a slow reader stalls
    /// every thread that logs.
    pub fn add(&self, stream: impl Write + Send + 'static) {
        if let Ok(mut readers) = self.readers.lock() {
            readers.push(Reader {
                stream: Box::new(stream),
                pending: Vec::new(),
            });
        }
    }

    /// How many readers are connected.
    pub fn readers(&self) -> usize {
        self.readers.lock().map_or(0, |readers| readers.len())
    }
}

/// Every write succeeds whole, so the fmt layer hands over one event per
/// call; what each reader cannot take now is its loss, not the writer's.
impl Write for &Socket {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if let Ok(mut readers) = self.readers.lock() {
            readers.retain_mut(|reader| reader.send(buf).is_ok());
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Socket {
    type Writer = &'a Socket;

    fn make_writer(&'a self) -> Self::Writer {
        self
    }
}

/// Holds the socket and its pid file; dropping it removes both.
pub struct Listening {
    socket: PathBuf,
    pid: PathBuf,
}

impl Drop for Listening {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.socket);
        let _ = std::fs::remove_file(&self.pid);
    }
}

/// The pid file beside a socket: `log.pid` for `log.sock`.
#[cfg(unix)]
fn pid_path(socket: &Path) -> PathBuf {
    socket.with_extension("pid")
}

/// Listens at `path` on a thread of its own, adding each reader that
/// connects to `socket`, and writes this process's pid beside it. A socket
/// that answers belongs to the synth that started first, and is left to it;
/// the error names that synth's pid. One nobody answers on was left by a
/// synth that did not exit cleanly, and is replaced.
#[cfg(unix)]
pub fn listen(path: &Path, socket: &Socket) -> Result<Listening, ListenError> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    use std::os::unix::net::{UnixListener, UnixStream};

    let pid = pid_path(path);
    if UnixStream::connect(path).is_ok() {
        let holder = std::fs::read_to_string(&pid)
            .ok()
            .and_then(|text| text.trim().parse::<u32>().ok());
        return Err(ListenError::Held {
            holder,
            socket: path.to_path_buf(),
        });
    }
    if let Some(dir) = path.parent() {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .map_err(ListenError::io("create", dir))?;
    }
    for stale in [path, &pid] {
        match std::fs::remove_file(stale) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                return Err(ListenError::io("remove", stale)(e));
            }
            _ => {}
        }
    }
    let listener = UnixListener::bind(path).map_err(ListenError::io("bind", path))?;
    let listening = Listening {
        socket: path.to_path_buf(),
        pid: pid.clone(),
    };
    // the fallback, `$XDG_STATE_HOME/synth`, may be readable by others
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
        .map_err(ListenError::io("restrict", path))?;
    std::fs::write(&pid, format!("{}\n", std::process::id()))
        .map_err(ListenError::io("write", &pid))?;

    let socket = socket.clone();
    std::thread::Builder::new()
        .name("log socket".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                if stream.set_nonblocking(true).is_ok() {
                    socket.add(stream);
                }
            }
        })
        .map_err(|source| ListenError::Thread { source })?;
    Ok(listening)
}

/// Why the live log socket was not opened.
#[cfg(unix)]
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ListenError {
    /// Another synth answers on the socket; `holder` is its pid when its
    /// pid file reads as one.
    #[error("{} holds {}", holder_shown(*holder), socket.display())]
    Held {
        holder: Option<u32>,
        socket: PathBuf,
    },

    #[error("{action} {}", path.display())]
    Io {
        action: &'static str,
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("start the log socket thread")]
    Thread {
        #[source]
        source: io::Error,
    },
}

#[cfg(unix)]
impl ListenError {
    fn io<'a>(action: &'static str, path: &'a Path) -> impl FnOnce(io::Error) -> Self + 'a {
        move |source| Self::Io {
            action,
            path: path.to_path_buf(),
            source,
        }
    }
}

#[cfg(unix)]
fn holder_shown(holder: Option<u32>) -> String {
    match holder {
        Some(pid) => format!("synth {pid}"),
        None => "another synth".to_string(),
    }
}

/// Each line of the log, live from `socket` while synth runs, otherwise
/// from the files `file` was rotated to, oldest first, then from `file`
/// as it grows, until `line` fails. After the socket closes,
/// the file is followed from its end, so no line is passed twice.
pub fn follow(
    socket: Option<&Path>,
    file: &Path,
    mut line: impl FnMut(&str) -> io::Result<()>,
) -> io::Result<()> {
    let from_end = live(socket, &mut line)?;
    if !from_end {
        for rotated in rotated(file) {
            history(&rotated, &mut line)?;
        }
    }
    tail(file, from_end, &mut line)
}

/// Passes each line from `socket` until it closes; false when no synth
/// holds it.
#[cfg(unix)]
fn live(socket: Option<&Path>, line: &mut impl FnMut(&str) -> io::Result<()>) -> io::Result<bool> {
    use std::io::{BufRead, BufReader};

    let Some(stream) = socket.and_then(|path| std::os::unix::net::UnixStream::connect(path).ok())
    else {
        return Ok(false);
    };
    for text in BufReader::new(stream).lines() {
        line(&text?)?;
    }
    Ok(true)
}

/// Windows has no live log; the file is all there is.
#[cfg(not(unix))]
fn live(_: Option<&Path>, _: &mut impl FnMut(&str) -> io::Result<()>) -> io::Result<bool> {
    Ok(false)
}

/// Each line of the rotated file at `path`; one removed meanwhile has
/// none.
fn history(path: &Path, line: &mut impl FnMut(&str) -> io::Result<()>) -> io::Result<()> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    for text in String::from_utf8_lossy(&bytes).lines() {
        line(text)?;
    }
    Ok(())
}

/// Follows `path` as `tail -F` does: through its absence, and from the
/// start again once a new session rotates it.
fn tail(
    path: &Path,
    from_end: bool,
    line: &mut impl FnMut(&str) -> io::Result<()>,
) -> io::Result<()> {
    let mut at = None::<u64>;
    let mut partial = Vec::new();
    loop {
        match File::open(path) {
            Ok(mut file) => {
                let len = file.metadata()?.len();
                let start = match at {
                    None if from_end => len,
                    Some(at) if at <= len => at,
                    _ => {
                        partial.clear();
                        0
                    }
                };
                file.seek(SeekFrom::Start(start))?;
                let mut read = Vec::new();
                file.read_to_end(&mut read)?;
                at = Some(start + read.len() as u64);
                partial.extend_from_slice(&read);
                while let Some(end) = partial.iter().position(|&b| b == b'\n') {
                    let text: Vec<u8> = partial.drain(..=end).collect();
                    line(String::from_utf8_lossy(&text[..end]).trim_end_matches('\r'))?;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => at = Some(0),
            Err(e) => return Err(e),
        }
        std::thread::sleep(POLL);
    }
}

#[cfg(all(test, unix))]
mod socket_tests {
    use super::{listen, pid_path, ListenError, Socket};
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::unix::net::{UnixDatagram, UnixStream};
    use std::time::{Duration, Instant};

    fn line(n: usize) -> String {
        format!("event {n:06} {}\n", "x".repeat(200))
    }

    /// Whole lines only: a partial write is finished before the next line
    /// starts, and lines that found no room are dropped entirely.
    fn whole(received: &str) {
        for text in received.lines() {
            assert!(
                text.starts_with("event ") && text.len() == line(0).len() - 1,
                "torn line: {text:?}"
            );
        }
    }

    #[test]
    fn a_reader_that_never_reads_does_not_block_the_writer() {
        let (ours, mut theirs) = UnixStream::pair().unwrap();
        ours.set_nonblocking(true).unwrap();
        let socket = Socket::default();
        socket.add(ours);

        let started = Instant::now();
        // far more than a socket buffer holds
        for n in 0..20_000 {
            (&socket).write_all(line(n).as_bytes()).unwrap();
        }
        assert!(started.elapsed() < Duration::from_secs(5));
        assert_eq!(socket.readers(), 1, "a slow reader stays connected");

        theirs.set_nonblocking(true).unwrap();
        let mut received = Vec::new();
        let _ = theirs.read_to_end(&mut received);
        let received = String::from_utf8(received).unwrap();
        assert!(received.lines().count() < 20_000, "some were dropped");

        // the next event finishes any torn line, then goes out whole
        (&socket).write_all(line(20_000).as_bytes()).unwrap();
        let mut rest = Vec::new();
        let _ = theirs.read_to_end(&mut rest);
        let all = received + std::str::from_utf8(&rest).unwrap();
        whole(&all);
        assert!(all.ends_with(&line(20_000)));
    }

    #[test]
    fn a_reader_that_hangs_up_is_dropped() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        ours.set_nonblocking(true).unwrap();
        let socket = Socket::default();
        socket.add(ours);
        // macOS fails a write only once the peer's last copy is closed
        let _closing = crate::spawn::closing();
        drop(theirs);
        (&socket).write_all(line(0).as_bytes()).unwrap();
        assert_eq!(socket.readers(), 0);
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("synth-log-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_connected_reader_gets_each_line() {
        let dir = temp("listen");
        let path = dir.join("log.sock");
        // left by a synth that did not exit cleanly; not a dropped listener,
        // which a child another test spawns can keep accepting until it execs
        drop(UnixDatagram::bind(&path).unwrap());
        std::fs::write(pid_path(&path), "1\n").unwrap();

        let socket = Socket::default();
        let listening = listen(&path, &socket).unwrap();
        let pid = std::fs::read_to_string(pid_path(&path)).unwrap();
        assert_eq!(pid.trim(), std::process::id().to_string());
        let stream = UnixStream::connect(&path).unwrap();
        while socket.readers() == 0 {
            std::thread::sleep(Duration::from_millis(5));
        }

        (&socket).write_all(line(1).as_bytes()).unwrap();
        let mut got = String::new();
        BufReader::new(stream).read_line(&mut got).unwrap();
        assert_eq!(got, line(1));

        drop(listening);
        assert!(!path.exists() && !pid_path(&path).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_second_synth_is_told_who_holds_the_socket() {
        let dir = temp("held");
        let path = dir.join("log.sock");
        let first = listen(&path, &Socket::default()).unwrap();
        let Err(error) = listen(&path, &Socket::default()) else {
            panic!("a second listener takes a held socket");
        };
        let pid = std::process::id();
        assert!(
            matches!(error, ListenError::Held { holder: Some(held), .. } if held == pid),
            "{error}"
        );
        let holder = format!("synth {pid} holds");
        assert!(error.to_string().contains(&holder), "{error}");
        assert!(path.exists(), "the holder keeps its socket");
        drop(first);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
mod tests;
