use super::*;

#[test]
fn the_realtime_settings_are_read() {
    let config =
        user("return { linux = { realtime = { priority = 7, cpu_limit_ms = 50 } } }").unwrap();
    assert_eq!(config.linux.realtime.priority, 7);
    assert_eq!(config.linux.realtime.cpu_limit, Duration::from_millis(50));
}

#[test]
fn the_realtime_recovery_settings_are_read() {
    let config =
        user("return { linux = { realtime = { recover_ms = 250, demotions_max = 0 } } }").unwrap();
    assert_eq!(config.linux.realtime.recover, Duration::from_millis(250));
    assert_eq!(config.linux.realtime.demotions_max, 0);
}

#[test]
fn priority_zero_is_allowed() {
    let config = user("return { linux = { realtime = { priority = 0 } } }").unwrap();
    assert_eq!(config.linux.realtime.priority, 0);
}

#[test]
fn the_realtime_settings_out_of_bounds_are_errors_at_their_path() {
    for (source, path) in [
        (
            "return { linux = { realtime = { priority = 100 } } }",
            "linux.realtime.priority",
        ),
        (
            "return { linux = { realtime = { cpu_limit_ms = 5 } } }",
            "linux.realtime.cpu_limit_ms",
        ),
        (
            "return { linux = { realtime = { cpu_limit_ms = 20000 } } }",
            "linux.realtime.cpu_limit_ms",
        ),
        (
            "return { linux = { realtime = { recover_ms = 50 } } }",
            "linux.realtime.recover_ms",
        ),
        (
            "return { linux = { realtime = { recover_ms = 70000 } } }",
            "linux.realtime.recover_ms",
        ),
        (
            "return { linux = { realtime = { demotions_max = 101 } } }",
            "linux.realtime.demotions_max",
        ),
    ] {
        let error = inner(user(source).expect_err(source));
        assert_eq!(fields(&error).join("."), path);
        assert!(
            matches!(error.kind(), ErrorKind::OutOfRange { .. }),
            "{error:?}"
        );
    }
}
