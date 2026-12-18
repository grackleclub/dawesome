//! Where a settings file's tables and keys sit in its text, skipping its
//! strings and comments, so it can be edited without being rewritten.

use std::ops::Range;

/// The tables and keys of the table a file returns.
#[derive(Debug, Default)]
pub(super) struct Layout {
    /// opened in the returned table, in the order they open; the first is
    /// that table itself
    pub(super) tables: Vec<Table>,
    pub(super) keys: Vec<Key>,
}

#[derive(Debug)]
pub(super) struct Table {
    /// the keys from the returned table down to this one
    pub(super) path: Vec<String>,
    pub(super) open: usize,
    pub(super) close: usize,
    /// just past the last code before `close`
    pub(super) last: usize,
}

#[derive(Debug)]
pub(super) struct Key {
    pub(super) path: Vec<String>,
    /// counted from 0
    pub(super) line: usize,
    /// the string literal it is set to, quotes included, when it is one
    pub(super) string: Option<Range<usize>>,
}

/// Where a table opened, under which key, and whether it is the returned
/// table or inside it.
struct Open {
    key: Option<String>,
    index: Option<usize>,
}

/// One piece of code.
enum Token<'a> {
    Str,
    Open,
    Close,
    Word { word: &'a str, assigns: bool },
    Equals,
    Other,
}

pub(super) fn scan(source: &str) -> Layout {
    let bytes = source.as_bytes();
    let mut layout = Layout::default();
    let mut stack: Vec<Open> = Vec::new();
    let mut last = 0;
    let mut returning = false;
    // the key just assigned: it names a table opened next, and takes a
    // string set next
    let mut pending: Option<(String, Option<usize>)> = None;
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if source[i..].starts_with("--") {
            i = match long_bracket(source, i + 2) {
                Some(end) => end,
                None => source[i..].find('\n').map_or(source.len(), |n| i + n),
            };
            continue;
        }
        let start = i;
        let token = match c {
            b'"' | b'\'' => {
                i = quoted(bytes, i);
                Token::Str
            }
            b'[' if long_bracket(source, i).is_some() => {
                i = long_bracket(source, i).unwrap_or(source.len());
                Token::Str
            }
            b'{' => {
                i += 1;
                Token::Open
            }
            b'}' => {
                i += 1;
                Token::Close
            }
            b'=' if bytes.get(i + 1) != Some(&b'=') => {
                i += 1;
                Token::Equals
            }
            c if c.is_ascii_alphabetic() || c == b'_' => {
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let after = source[i..].trim_start();
                Token::Word {
                    word: &source[start..i],
                    assigns: after.starts_with('=') && !after.starts_with("=="),
                }
            }
            _ => {
                i += 1;
                Token::Other
            }
        };
        let inside = stack.last().is_some_and(|open| open.index.is_some());
        let mut next = None;
        match token {
            Token::Open => {
                let key = pending.take().map(|(key, _)| key);
                let index = (returning && stack.is_empty() || inside).then(|| {
                    let mut path = path_of(&stack, &layout);
                    path.extend(key.clone().filter(|_| inside));
                    layout.tables.push(Table {
                        path,
                        open: start,
                        close: start,
                        last: i,
                    });
                    layout.tables.len() - 1
                });
                stack.push(Open { key, index });
            }
            Token::Close => {
                if let Some(index) = stack.pop().and_then(|open| open.index) {
                    layout.tables[index].close = start;
                    layout.tables[index].last = last;
                }
            }
            Token::Str => {
                if let Some((_, Some(key))) = pending {
                    layout.keys[key].string = Some(start..i);
                }
            }
            Token::Equals => next = pending.take(),
            Token::Word {
                word,
                assigns: true,
            } => {
                let key = inside.then(|| {
                    let mut path = path_of(&stack, &layout);
                    path.push(word.to_string());
                    layout.keys.push(Key {
                        path,
                        line: source[..start].matches('\n').count(),
                        string: None,
                    });
                    layout.keys.len() - 1
                });
                next = Some((word.to_string(), key));
            }
            Token::Word { .. } | Token::Other => {}
        }
        returning = matches!(token, Token::Word { word: "return", .. });
        pending = next;
        last = i;
    }
    layout
}

/// The keys of the open tables inside the returned one.
fn path_of(stack: &[Open], layout: &Layout) -> Vec<String> {
    match stack.iter().rev().find_map(|open| open.index) {
        Some(index) => {
            let mut path = layout.tables[index].path.clone();
            let deeper = stack
                .iter()
                .skip_while(|open| open.index != Some(index))
                .skip(1);
            path.extend(deeper.filter_map(|open| open.key.clone()));
            path
        }
        None => Vec::new(),
    }
}

/// Past the end of the string quoted at `start`.
fn quoted(bytes: &[u8], start: usize) -> usize {
    let quote = bytes[start];
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'\n' => return i,
            c if c == quote => return i + 1,
            _ => i += 1,
        }
    }
    bytes.len()
}

/// Past the end of a long bracket, `[[…]]` or `[==[…]==]`, opening at
/// `start`, when one does.
fn long_bracket(source: &str, start: usize) -> Option<usize> {
    let rest = source.get(start..)?.strip_prefix('[')?;
    let level = rest.len() - rest.trim_start_matches('=').len();
    let body = rest[level..].strip_prefix('[')?;
    let close = format!("]{}]", "=".repeat(level));
    let offset = source.len() - body.len();
    Some(
        body.find(&close)
            .map_or(source.len(), |end| offset + end + close.len()),
    )
}
