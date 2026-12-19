use std::ops::Range;

/// Where `field = value` sits on `line`, matching `field` as a whole word.
pub fn column(line: &str, field: &str) -> Option<Range<usize>> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    line.match_indices(field).find_map(|(start, _)| {
        let end = start + field.len();
        let before = line[..start].chars().next_back();
        let rest = &line[end..];
        if before.is_some_and(word) || rest.chars().next().is_some_and(word) {
            return None;
        }
        let after = rest.trim_start().strip_prefix('=')?;
        if after.starts_with('=') {
            return None;
        }
        let value = line.len() - after.len();
        Some(start..value + value_len(after))
    })
}

/// The length of the Lua value `text` starts with, up to the `,` or
/// closing bracket that ends it, without trailing space.
fn value_len(text: &str) -> usize {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    let mut end = text.len();
    for (i, c) in text.char_indices() {
        if let Some(q) = quote {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                _ if c == q => quote = None,
                _ => {}
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '{' | '[' => depth += 1,
            ')' | '}' | ']' if depth == 0 => {
                end = i;
                break;
            }
            ')' | '}' | ']' => depth -= 1,
            ',' | ';' if depth == 0 => {
                end = i;
                break;
            }
            _ => {}
        }
    }
    text[..end].trim_end().len()
}

/// Where the call to the constructor `name` sits on `line`: `name`, or a
/// name it starts when it ends in `.`, then its arguments up to the
/// closing parenthesis.
pub fn call(line: &str, name: &str) -> Option<Range<usize>> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    line.match_indices(name).find_map(|(start, _)| {
        let before = line[..start].chars().next_back();
        if before.is_some_and(|c| word(c) || c == '.') {
            return None;
        }
        let mut rest = &line[start + name.len()..];
        if name.ends_with('.') {
            let ident = rest.len() - rest.trim_start_matches(word).len();
            if ident == 0 {
                return None;
            }
            rest = &rest[ident..];
        } else if rest.chars().next().is_some_and(word) {
            return None;
        }
        let open = rest.len() - rest.trim_start().len();
        let args = rest[open..].strip_prefix('(')?;
        let end = line.len() - rest.len() + open + 1 + closing(args)? + 1;
        Some(start..end)
    })
}

/// Where the `)` that closes an argument list starting at `args` is.
fn closing(args: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (i, c) in args.char_indices() {
        if let Some(q) = quote {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                _ if c == q => quote = None,
                _ => {}
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '{' | '[' => depth += 1,
            ')' if depth == 0 => return Some(i),
            ')' | '}' | ']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    None
}
