use super::*;

/// `source` rewritten, which must update it.
fn updated(source: &str) -> (String, Vec<String>) {
    match rewrite(source, "test").unwrap() {
        Rewritten::Updated { text, added } => (text, added),
        other => panic!("{source}: {other:?}"),
    }
}

/// The table `source` returns, as written, in `lua`.
fn table(lua: &mlua::Lua, source: &str) -> mlua::Table {
    run(lua, source, "test").unwrap()
}

#[test]
fn the_users_values_are_kept_and_set() {
    let source = "return { version = '0.0.1', buffer = { size = 2 * 64 }, editor = 'nvim' }";
    let (text, _) = updated(source);
    let lua = lua().unwrap();
    let new = table(&lua, &text);
    let buffer: mlua::Table = new.get("buffer").unwrap();
    assert_eq!(buffer.get::<u32>("size").unwrap(), 128);
    assert_eq!(new.get::<String>("editor").unwrap(), "nvim");
    assert_eq!(user(&text).unwrap(), user(source).unwrap());
}

#[test]
fn every_other_option_is_named_and_left_at_its_default() {
    let source = "return { version = '0.0.1', buffer = { size = 128 } }";
    let (text, added) = updated(source);
    assert_eq!(lacking(&text, "test").unwrap(), None);
    assert!(added.contains(&"tui.poll".to_string()), "{added:?}");
    let lua = lua().unwrap();
    let new = table(&lua, &text);
    let tui: mlua::Table = new.get("tui").unwrap();
    assert_eq!(tui.get::<mlua::Value>("poll").unwrap(), mlua::Value::Nil);
    let buffer: mlua::Table = new.get("buffer").unwrap();
    assert_eq!(buffer.get::<mlua::Value>("max").unwrap(), mlua::Value::Nil);
}

#[test]
fn the_version_is_this_one() {
    let (text, _) = updated("return { version = '0.0.1' }");
    assert_eq!(
        version(&table(&lua().unwrap(), &text), "test").unwrap(),
        Some(built_in())
    );
}

#[test]
fn a_function_options_source_is_copied() {
    let source = "return {\n\tversion = '0.0.1',\n\tbuffer = {\n\t\tfallback = function(n)\n\t\t\treturn 3 * n\n\t\tend,\n\t},\n}\n";
    let (text, _) = updated(source);
    assert!(
        text.contains("function(n)\n\t\t\treturn 3 * n\n\t\tend"),
        "{text}"
    );
    assert_eq!(user(&text).unwrap(), user(source).unwrap());
}

#[test]
fn a_function_set_from_a_local_is_copied() {
    let source = "local f = function(n) return 4 * n end\nreturn { version = '0.0.1', buffer = { fallback = f } }\n";
    let (text, _) = updated(source);
    assert!(text.contains("function(n) return 4 * n end"), "{text}");
}

#[test]
fn a_function_that_reads_its_files_locals_is_refused() {
    let source = "local k = 3\nreturn { version = '0.0.1', buffer = { fallback = function(n) return k * n end } }\n";
    let got = rewrite(source, "test").unwrap();
    assert!(
        matches!(got, Rewritten::Refused(Refusal::Broken(_))),
        "{got:?}"
    );
}

#[test]
fn a_rewrite_that_loads_differently_is_refused() {
    let source = "return { version = '0.0.1', buffer = { size = 128 } }";
    let (text, _) = updated(source);
    let changed = text.replace("size = 128", "size = 256");
    assert!(matches!(
        verified(source, &changed, "test").unwrap(),
        Err(Refusal::Mismatch)
    ));
    assert!(matches!(verified(source, &text, "test").unwrap(), Ok(())));
}

#[test]
fn remarks_that_look_like_options_cause_no_duplicate_or_refusal() {
    let source = "return {\n\tversion = '0.0.1',\n\t-- editor = nvim\n\t-- x = x + 1\n\tbuffer = { size = 128 },\n}\n";
    let (text, _) = updated(source);
    let editor = text
        .lines()
        .filter(|line| {
            let line = line.trim_start();
            line.starts_with("editor =") || line.starts_with("-- editor =")
        })
        .count();
    assert_eq!(editor, 1, "{text}");
    assert!(!text
        .lines()
        .any(|line| line.trim_start().starts_with("-- x =")));
}

#[test]
fn a_current_file_is_left_alone() {
    assert!(matches!(
        rewrite(&template().unwrap(), "test").unwrap(),
        Rewritten::Current
    ));
}

#[test]
fn a_version_only_gap_writes_nothing() {
    let old = template()
        .unwrap()
        .replacen(&format!("\"{}\"", built_in()), "\"0.0.1\"", 1);
    assert!(matches!(rewrite(&old, "test").unwrap(), Rewritten::Current));
}

#[test]
fn a_key_this_version_lacks_is_dropped_not_rewritten() {
    let old = "return { version = '0.25.0', log = { trim_size_kb = 512 } }";
    assert!(
        matches!(rewrite(old, "test").unwrap(), Rewritten::Dropped(keys) if keys == ["log.trim_size_kb"])
    );
}

#[test]
fn a_file_that_does_not_load_is_refused() {
    for source in [
        "return { version = '999.0.0' }",
        "return {",
        "return 1",
        "return { version = '0.0.1', buffer = { size = 'big' } }",
    ] {
        assert!(
            matches!(
                rewrite(source, "test").unwrap(),
                Rewritten::Refused(Refusal::Invalid(_))
            ),
            "{source}"
        );
    }
}

#[test]
fn strings_and_floats_are_written_back_exactly() {
    let source = "return { version = '0.0.1', editor = 'a\"b\\nc\\0d\\'', note = { duration_default = 0.1 } }";
    let (text, _) = updated(source);
    let lua = lua().unwrap();
    let new = table(&lua, &text);
    let editor: mlua::LuaString = new.get("editor").unwrap();
    assert_eq!(editor.as_bytes().as_ref(), b"a\"b\nc\0d'");
    let note: mlua::Table = new.get("note").unwrap();
    assert_eq!(note.get::<f64>("duration_default").unwrap(), 0.1);
}

#[test]
fn a_function_beside_another_on_its_line_is_copied() {
    let source = "local h = function(n) return n end; return { version = '0.0.1', buffer = { fallback = function(n) return 3 * n end } }\n";
    let (text, _) = updated(source);
    assert!(text.contains("function(n) return 3 * n end"), "{text}");
}

#[test]
fn an_outdated_file_that_does_not_load_gives_its_own_fault() {
    let source = "return { version = '0.0.1', buffer = { size = 'big' } }";
    let Rewritten::Refused(Refusal::Invalid(cause)) = rewrite(source, "test").unwrap() else {
        panic!("not refused as invalid");
    };
    assert!(
        !matches!(cause.kind(), ErrorKind::ConfigOutdated { .. }),
        "{cause:?}"
    );
}

#[test]
fn a_lua_error_is_carried_as_the_cause() {
    let source = "error('boom') return { version = '0.0.1' }";
    let Rewritten::Refused(Refusal::Invalid(cause)) = rewrite(source, "test").unwrap() else {
        panic!("not refused as invalid");
    };
    assert!(
        matches!(
            cause.kind(),
            ErrorKind::Run {
                source: mlua::Error::RuntimeError(_),
                ..
            }
        ),
        "{cause:?}"
    );
}
