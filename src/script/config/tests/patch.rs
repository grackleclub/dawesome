use super::*;

/// `source` patched, which must update it.
fn updated(source: &str) -> String {
    match patch(source, "test").unwrap() {
        Patched::Updated(text) => text,
        other => panic!("{source}: {other:?}"),
    }
}

/// Every byte of `source` but its version's value is in `patched`, in
/// order: patching only adds.
fn kept_in_order(source: &str, patched: &str) -> bool {
    let version = format!("\"{}\"", built_in());
    let source = source.replace("\"0.0.1\"", &version);
    let mut rest = patched.chars();
    source.chars().all(|c| rest.any(|new| new == c))
}

#[test]
fn a_users_comments_helpers_and_expressions_survive() {
    let source = "-- my settings\n\
        local function double(n) return 2 * n end\n\
        return {\n\
        \tversion = \"0.0.1\",\n\
        \tbuffer = { size = 2 * 256 }, -- mine\n\
        \ttui = {\n\
        \t\tpoll = double(4),\n\
        \t},\n\
        }\n";
    let patched = updated(source);
    assert!(kept_in_order(source, &patched), "{patched}");
    for line in [
        "-- my settings",
        "local function double(n) return 2 * n end",
        "\t\tpoll = double(4),",
    ] {
        assert!(patched.lines().any(|new| new == line), "{line}\n{patched}");
    }
    assert_eq!(lacking(&patched, "test").unwrap(), None);
    assert!(!outdated_in(&patched, "test").unwrap(), "{patched}");
    let settings = user(&patched).unwrap();
    assert_eq!(settings.buffer.size, Some(512));
    assert_eq!(
        settings,
        user(&source.replace("0.0.1", &built_in().to_string())).unwrap()
    );
}

#[test]
fn a_patched_file_loads_as_the_users_did() {
    for source in [
        "return { version = '0.0.1' }",
        "return { version = '0.0.1', buffer = { size = 128 } }",
        "return { tui = { meter_floor = -90, poll = 8.5 } }",
        "return { version = '0.0.1', tui = { meter_latency = { render = { warn = 6 }, ceil = 50 } } }",
        "return { version = '0.0.1', log = { level = synth.log.level.warn, size = 0, strict = true } }",
        "local floor = -48 return { version = '0.0.1', tui = { meter_floor = floor, spectrum = { floor = floor * 2 } } }",
        "return {\n\tversion = '0.0.1',\n\tinput = { queue = 512 }\n}\n",
    ] {
        let patched = updated(source);
        assert_eq!(lacking(&patched, "test").unwrap(), None, "{patched}");
        assert!(!outdated_in(&patched, "test").unwrap(), "{patched}");
        let lua = lua().unwrap();
        let over = run(&lua, source, "test").unwrap();
        assert_eq!(user(&patched).unwrap(), overlaid(&lua, &over).unwrap(), "{patched}");
    }
}

#[test]
fn a_version_only_gap_writes_nothing() {
    let aged = template()
        .unwrap()
        .replacen(&format!("\"{}\"", built_in()), "\"0.0.1\"", 1);
    assert!(matches!(patch(&aged, "test").unwrap(), Patched::Current));
}

#[test]
fn a_current_file_is_left_alone() {
    assert!(matches!(
        patch(&template().unwrap(), "test").unwrap(),
        Patched::Current
    ));
}

#[test]
fn a_file_with_no_return_table_is_not_patched() {
    let source = "local t = { version = '0.0.1' }\nreturn t\n";
    assert!(matches!(patch(source, "test").unwrap(), Patched::Unsafe(_)));
}

#[test]
fn a_key_this_version_lacks_is_dropped_not_patched() {
    let old = "return { version = '0.25.0', log = { trim_size_kb = 512 } }";
    assert!(
        matches!(patch(old, "test").unwrap(), Patched::Dropped(keys) if keys == ["log.trim_size_kb"])
    );
}

#[test]
fn a_file_from_a_newer_synth_is_not_patched() {
    assert!(matches!(
        patch("return { version = '999.0.0' }", "test")
            .as_ref()
            .map_err(Error::kind),
        Err(ErrorKind::ConfigNewer { .. })
    ));
}

/// What patching `source` gave, checked: when it updates, the file loads
/// as the user's did and names every option. `true` when it updated.
fn unsafe_or_correct(source: &str) -> bool {
    match patch(source, "test").unwrap() {
        Patched::Updated(patched) => {
            let lua = lua().unwrap();
            let over = run(&lua, source, "test").unwrap();
            assert_eq!(
                user(&patched).unwrap(),
                overlaid(&lua, &over).unwrap(),
                "{patched}"
            );
            assert_eq!(lacking(&patched, "test").unwrap(), None, "{patched}");
            true
        }
        Patched::Unsafe(_) => false,
        other => panic!("{source}: {other:?}"),
    }
}

#[test]
fn awkward_text_is_patched_correctly() {
    for source in [
        "--[==[ { } ]] ]==]\nreturn { version = '0.0.1' }",
        "return { version = '0.0.1', editor = \"vim -- { \\\" }\" }",
        "return { version = '0.0.1', editor = [[ code } --wait ]] }",
        "return { version = '0.0.1'; buffer = { size = 128; }; }",
        "return { version = '0.0.1', input = { queue = 512 } }",
        "return {\n\tversion = '0.0.1',\n\tinput = { queue = 512, },\n}\n",
        "return { version = '0.0.1', tui = { meter_latency = { render = { warn = 6 } } } }",
        "local größe = 512\nreturn { version = \"0.30.0\", input = { queue = größe } }",
        "local function budget(w, d) return { warn = w, danger = d } end\n\
         return { version = '0.0.1', tui = { meter_latency = { render = budget(6, 12) } } }",
    ] {
        assert!(unsafe_or_correct(source), "{source}");
    }
}

#[test]
fn what_it_cannot_follow_is_left_alone() {
    for source in [
        "return { version = '0.0.1', [\"buffer\"] = { size = 128 } }",
        "local t = { version = '0.0.1' }\nreturn t\n",
        "local function id(t) return t end\nreturn id({ version = '0.0.1' })\n",
        // a group set by a variable would be shadowed by the template's
        "local kb = { velocity_default = 127 }\nreturn { version = '0.0.1', input = { keyboard = kb } }",
    ] {
        assert!(!unsafe_or_correct(source), "{source}");
    }
}

#[test]
fn a_crlf_file_gets_crlf_lines() {
    let patched = updated("return {\r\n\tversion = '0.0.1',\r\n}\r\n");
    assert!(!patched.replace("\r\n", "").contains('\n'), "{patched:?}");
}

#[test]
fn no_line_is_left_with_trailing_space() {
    for source in [
        "return { version = '0.0.1', tui = { poll = 8 } }\n",
        "return { tui = { poll = 8 } }\n",
    ] {
        let patched = updated(source);
        assert!(
            patched.lines().all(|line| line == line.trim_end()),
            "{patched}"
        );
        assert!(!patched.contains("\n\n"), "{patched}");
    }
}

#[test]
fn an_inserted_line_can_be_uncommented() {
    let patched = updated("return {\n\tversion = '0.0.1',\n\tinput = { queue = 512 }\n}\n");
    let lua = lua().unwrap();
    let every = crate::script::config::lacking::uncommented(&lua, &patched);
    assert!(user(&every).is_ok(), "{every}");
}

#[test]
fn a_remark_that_looks_like_an_option_is_not_one() {
    let template = template().unwrap();
    let remark = template.replacen(&format!("\"{}\"", built_in()), "\"0.0.1\"", 1)
        + "-- size = 512 was too small\n";
    assert_eq!(lacking(&remark, "test").unwrap(), None);
}
