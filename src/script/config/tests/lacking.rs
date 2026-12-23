use super::*;

/// `source` with its version set to an old one.
fn aged(source: &str) -> String {
    source.replacen(&format!("\"{}\"", built_in()), "\"0.0.1\"", 1)
}

#[test]
fn a_current_file_lacks_nothing() {
    assert_eq!(lacking(&template().unwrap(), "test", None).unwrap(), None);
}

#[test]
fn an_old_template_lacks_only_the_options_it_never_named() {
    let old: String = aged(&template().unwrap())
        .lines()
        .filter(|line| !line.trim_start().starts_with("-- poll ="))
        .map(|line| format!("{line}\n"))
        .collect();
    let lacking = lacking(&old, "test", None).unwrap().expect("outdated");
    assert_eq!(lacking.since.as_deref(), Some("0.0.1"));
    assert_eq!(lacking.options, ["tui.poll"]);
}

#[test]
fn an_old_file_that_sets_little_lacks_the_rest() {
    let lacking = lacking(
        "return { version = '0.0.1', tui = { poll = 8 } }",
        "test",
        None,
    )
    .unwrap()
    .expect("outdated");
    assert!(!lacking.options.contains(&"tui.poll".to_string()));
    assert!(lacking.options.contains(&"buffer.size".to_string()));
}

#[test]
fn a_file_with_no_version_lacks_options_since_nothing() {
    let lacking = lacking("return {}", "test", None)
        .unwrap()
        .expect("outdated");
    assert_eq!(lacking.since, None);
}

#[test]
fn an_old_version_with_every_option_is_current() {
    assert_eq!(
        lacking(&aged(&template().unwrap()), "test", None).unwrap(),
        None
    );
}
