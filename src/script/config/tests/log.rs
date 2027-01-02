use super::*;

#[test]
fn the_stream_window_is_read() {
    let config = user("return { log = { stream_ms = 250 } }").unwrap();
    assert_eq!(config.log.stream, Duration::from_millis(250));
}

#[test]
fn a_stream_window_out_of_bounds_is_an_error_at_its_path() {
    for source in [
        "return { log = { stream_ms = 50 } }",
        "return { log = { stream_ms = 70000 } }",
    ] {
        let error = inner(user(source).expect_err(source));
        assert_eq!(fields(&error).join("."), "log.stream_ms");
        assert!(
            matches!(error.kind(), ErrorKind::OutOfRange { .. }),
            "{error:?}"
        );
    }
}
