use super::*;

#[test]
fn versions_parse_and_order_as_semver() {
    let parsed = |text: &str| {
        let lua = lua().unwrap();
        let table = lua.create_table().unwrap();
        table.set(field::VERSION, text).unwrap();
        version(&table, "test").ok().flatten()
    };
    let v = |text| parsed(text).unwrap_or_else(|| panic!("{text}"));
    assert!(v("0.17.1") < v("0.18.0-beta.1"));
    assert!(v("0.18.0-beta.1") < v("0.18.0-beta.2"));
    assert!(v("0.18.0-beta.2") < v("0.18.0"));
    assert!(v("0.9.0") < v("0.10.0"));
    assert_eq!(v("1.2.3-beta.4").to_string(), "1.2.3-beta.4");
    for bad in [
        "",
        "1.2",
        "1.2.3.4",
        "01.2.3",
        "1.2.x",
        "1.2.3-rc.1",
        "1.2.3-beta",
        "1.2.3+beef3d0",
        "v1.2.3",
    ] {
        assert_eq!(parsed(bad), None, "{bad}");
    }
}

#[test]
fn a_file_without_a_version_is_out_of_date() {
    assert!(outdated_in("return {}", "test").unwrap());
}

#[test]
fn a_file_older_than_the_built_in_is_out_of_date() {
    assert!(outdated_in("return { version = '0.0.1' }", "test").unwrap());
}

#[test]
fn a_file_as_new_is_current_and_loads() {
    let current = format!("return {{ version = '{}' }}", built_in());
    assert!(!outdated_in(&current, "test").unwrap());
    let running = format!("return {{ version = '{}' }}", env!("CARGO_PKG_VERSION"));
    assert_eq!(user(&running).unwrap(), resolve(None).unwrap());
}

/// A file from a release after this one, with a field this one rejects.
const NEWER: &str = "return { version = '999.0.0', tui = { pol = 16 } }";

#[test]
fn a_file_from_a_newer_synth_fails_before_its_fields_are_checked() {
    let newer = |error: Error| {
        matches!(error.kind(), ErrorKind::ConfigNewer { file, running }
            if file == "999.0.0" && running == env!("CARGO_PKG_VERSION"))
    };
    assert!(newer(user(NEWER).unwrap_err()));
    assert!(newer(outdated_in(NEWER, "test").unwrap_err()));
}

#[test]
fn a_file_from_a_newer_synth_is_not_rebuilt() {
    assert!(matches!(
        rebuild(NEWER, "test").as_ref().map_err(Error::kind),
        Err(ErrorKind::ConfigNewer { .. })
    ));
}

#[test]
fn an_older_file_still_migrates() {
    let old = "return { version = '0.20.0', tui = { source = { stream = 'output' } } }";
    assert_eq!(
        user(old).unwrap().tui.source_stream,
        StreamName::OutputAudio
    );
}

#[test]
fn trim_size_kb_moves_to_log_size() {
    let old = "return { version = '0.25.0', log = { trim_size_kb = 512 } }";
    assert_eq!(user(old).unwrap().log.size_kb, 512);
}

#[test]
fn a_log_level_is_a_constant_known_by_identity() {
    let config = user(&current("log = { level = synth.log.level.error }")).unwrap();
    assert_eq!(config.log.level, crate::spec::Severity::Error);
    let error = user(&current("log = { level = 'debug' }")).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::UnknownLevel { level, .. } if level == "\"debug\""),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_bad_version_is_named() {
    let error = user("return { version = '1.2' }").unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::ConfigVersion { name, version } if name == "test" && version == "1.2"),
        "{error}"
    );
    let error = inner(user("return { version = 1 }").unwrap_err());
    assert!(
        matches!(
            error.kind(),
            ErrorKind::WrongType {
                expected: "a string",
                ..
            }
        ),
        "{:?}",
        error.kind()
    );
    assert_eq!(fields(&error), ["version"]);
}
