//! Where a settings file's tables and keys sit in its text, skipping its
//! strings and comments, so it can be edited without being rewritten.
//! Anything it does not expect is an error, never a guess.

use std::ops::Range;

/// The tables and keys of the table a file returns.
#[derive(Debug, Default)]
pub(crate) struct Layout {
    /// opened in the returned table, in the order they open; the first is
    /// that table itself
    pub(crate) tables: Vec<Table>,
    pub(crate) keys: Vec<Key>,
    /// whether it sets a key as `["key"] =`, which it cannot follow
    pub(crate) bracketed: bool,
}

#[derive(Debug)]
pub(crate) struct Table {
    /// the keys from the returned table down to this one
    pub(crate) path: Vec<String>,
    pub(crate) open: usize,
    pub(crate) close: usize,
    /// just past the last code before `close`
    pub(crate) last: usize,
}

#[derive(Debug)]
pub(crate) struct Key {
    pub(crate) path: Vec<String>,
    /// counted from 0
    pub(crate) line: usize,
    /// the string literal it is set to, quotes included, when it is one
    pub(crate) string: Option<Range<usize>>,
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
    Word {
        word: &'a str,
        assigns: bool,
    },
    Equals,
    /// a `]` that a `=` follows: a bracketed key
    BracketKey,
    Other,
}

/// LuaJIT takes any byte past ASCII as part of a name.
fn name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte >= 0x80
}

/// Whether the code after `at` starts with an `=` that is not `==`.
fn assigns(bytes: &[u8], at: usize) -> bool {
    let rest = bytes.get(at..).unwrap_or_default();
    let rest = &rest[rest.iter().take_while(|b| b.is_ascii_whitespace()).count()..];
    rest.first() == Some(&b'=') && rest.get(1) != Some(&b'=')
}

pub(crate) fn scan(source: &str) -> Result<Layout, String> {
    let bytes = source.as_bytes();
    let mut layout = Layout::default();
    let mut stack: Vec<Open> = Vec::new();
    // functions and blocks open, so a `return` in a helper is not the file's
    let mut blocks = 0usize;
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
        if bytes[i..].starts_with(b"--") {
            i = match long_bracket(bytes, i + 2) {
                Some(end) => end.ok_or("a long comment never closes")?,
                None => bytes[i..]
                    .iter()
                    .position(|&b| b == b'\n')
                    .map_or(bytes.len(), |n| i + n),
            };
            continue;
        }
        let start = i;
        let token = match c {
            b'"' | b'\'' => {
                i = quoted(bytes, i).ok_or("a string never closes")?;
                Token::Str
            }
            b'[' if long_bracket(bytes, i).is_some() => {
                i = long_bracket(bytes, i)
                    .flatten()
                    .ok_or("a long string never closes")?;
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
            b']' if assigns(bytes, i + 1) => {
                i += 1;
                Token::BracketKey
            }
            b'=' if bytes.get(i + 1) != Some(&b'=') => {
                i += 1;
                Token::Equals
            }
            c if name_byte(c) && !c.is_ascii_digit() => {
                while i < bytes.len() && name_byte(bytes[i]) {
                    i += 1;
                }
                Token::Word {
                    word: source.get(start..i).ok_or("a name is not text")?,
                    assigns: assigns(bytes, i),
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
                let root = returning && stack.is_empty() && blocks == 0;
                if root {
                    // the last top-level return is the file's
                    layout = Layout::default();
                }
                let index = (root || inside).then(|| {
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
                let open = stack.pop().ok_or("a `}` closes nothing")?;
                if let Some(index) = open.index {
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
            Token::BracketKey => layout.bracketed |= inside,
            Token::Word { word, assigns } => {
                match word {
                    "function" | "if" | "do" | "repeat" => blocks += 1,
                    "end" | "until" => blocks = blocks.saturating_sub(1),
                    _ => {}
                }
                if assigns {
                    let key = inside.then(|| {
                        let mut path = path_of(&stack, &layout);
                        path.push(word.to_string());
                        layout.keys.push(Key {
                            path,
                            line: bytes[..start].iter().filter(|&&b| b == b'\n').count(),
                            string: None,
                        });
                        layout.keys.len() - 1
                    });
                    next = Some((word.to_string(), key));
                }
            }
            Token::Other => {}
        }
        returning = matches!(token, Token::Word { word: "return", .. });
        pending = next;
        last = i;
    }
    if !stack.is_empty() {
        return Err("a `{` never closes".to_string());
    }
    Ok(layout)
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

/// Past the end of the string quoted at `start`, when it closes on its line.
fn quoted(bytes: &[u8], start: usize) -> Option<usize> {
    let quote = bytes[start];
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'\n' => return None,
            c if c == quote => return Some(i + 1),
            _ => i += 1,
        }
    }
    None
}

/// Past the end of a long bracket, `[[…]]` or `[==[…]==]`, opening at
/// `start`, when one opens there; `Some(None)` when it never closes.
fn long_bracket(bytes: &[u8], start: usize) -> Option<Option<usize>> {
    let rest = bytes.get(start..)?.strip_prefix(b"[")?;
    let level = rest.iter().take_while(|&&b| b == b'=').count();
    let body = rest[level..].strip_prefix(b"[")?;
    let mut close = vec![b']'];
    close.extend(std::iter::repeat_n(b'=', level));
    close.push(b']');
    let offset = bytes.len() - body.len();
    Some(
        body.windows(close.len())
            .position(|window| window == close.as_slice())
            .map(|end| offset + end + close.len()),
    )
}

#[cfg(test)]
mod tests;
