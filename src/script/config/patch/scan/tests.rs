use super::*;

fn paths(layout: &Layout) -> Vec<String> {
    layout.keys.iter().map(|key| key.path.join(".")).collect()
}

#[test]
fn a_long_comment_hides_its_braces() {
    let layout = scan("--[==[ { ]] } ]==]\nreturn { a = 1 }\n").unwrap();
    assert_eq!(layout.tables.len(), 1);
    assert_eq!(paths(&layout), ["a"]);
}

#[test]
fn strings_hide_dashes_braces_and_escaped_quotes() {
    let source = "return { a = \"x -- { \\\" }\", b = 'y }', c = [[ } -- ]], d = 1 }";
    let layout = scan(source).unwrap();
    assert_eq!(paths(&layout), ["a", "b", "c", "d"]);
    let a = layout.keys[0].string.clone().unwrap();
    assert_eq!(&source[a], "\"x -- { \\\" }\"");
}

#[test]
fn semicolons_and_one_line_nesting() {
    let layout = scan("return { a = 1; b = { c = { d = 2 } }; }").unwrap();
    assert_eq!(paths(&layout), ["a", "b", "b.c", "b.c.d"]);
    let tables: Vec<_> = layout.tables.iter().map(|t| t.path.join(".")).collect();
    assert_eq!(tables, ["", "b", "b.c"]);
}

#[test]
fn a_bracketed_key_is_flagged() {
    assert!(scan("return { [\"keyboard\"] = {} }").unwrap().bracketed);
    assert!(
        !scan("local t = {}\nlocal x = t[1] == 2\nreturn { a = 1 }")
            .unwrap()
            .bracketed
    );
}

#[test]
fn a_returned_variable_or_call_has_no_table() {
    assert!(scan("local t = { a = 1 }\nreturn t\n")
        .unwrap()
        .tables
        .is_empty());
    assert!(scan("return make({ a = 1 })\n").unwrap().tables.is_empty());
}

#[test]
fn a_helper_that_returns_a_table_is_not_the_file() {
    let source = "local function budget(w, d) return { warn = w, danger = d } end\n\
        return { tui = { render = budget(1, 2) } }\n";
    let layout = scan(source).unwrap();
    assert_eq!(paths(&layout), ["tui", "tui.render"]);
}

#[test]
fn lines_count_through_crlf() {
    let layout = scan("return {\r\n\ta = 1,\r\n\tb = 2,\r\n}\r\n").unwrap();
    let lines: Vec<_> = layout.keys.iter().map(|key| key.line).collect();
    assert_eq!(lines, [1, 2]);
}

#[test]
fn a_name_past_ascii_does_not_panic() {
    let layout =
        scan("local größe = 512\nreturn { version = \"0.30.0\", input = { queue = größe } }")
            .unwrap();
    assert_eq!(paths(&layout), ["version", "input", "input.queue"]);
}

#[test]
fn what_never_closes_is_an_error() {
    assert!(scan("return { a = \"open }").is_err());
    assert!(scan("return { a = [[ open }").is_err());
    assert!(scan("return { a = 1").is_err());
}
