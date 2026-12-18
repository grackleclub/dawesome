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
