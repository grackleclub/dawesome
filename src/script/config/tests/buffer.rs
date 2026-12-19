use super::*;

#[test]
fn zero_leaves_the_buffer_to_the_platform() {
    let config = user("return { buffer = { size = 0 } }").unwrap();
    assert_eq!(config.buffer.size, None);
    // the platform's size steps from whatever it turns out to be
    assert_eq!(config.buffer.ladder(256), [256, 512, 1024]);
}

#[test]
fn the_buffer_size_is_read() {
    assert_eq!(
        user("return { buffer = { size = 128 } }")
            .unwrap()
            .buffer
            .size,
        Some(128)
    );
}

#[test]
fn the_ladder_doubles_from_the_size_up_to_max() {
    let config = user("return { buffer = { size = 48 } }").unwrap();
    assert_eq!(config.buffer.ladder(48), [48, 96, 192, 384, 768]);
    let config = user("return { buffer = { size = 64, max = 512 } }").unwrap();
    assert_eq!(config.buffer.ladder(64), [64, 128, 256, 512]);
}

#[test]
fn the_fallback_factor_builds_the_ladder() {
    let config =
        user("return { buffer = { size = 32, max = 2048, fallback_factor = 4 } }").unwrap();
    assert_eq!(config.buffer.ladder(32), [32, 128, 512, 2048]);
}

#[test]
fn a_bad_buffer_fails_the_load_naming_it() {
    for (source, path, expected) in [
        (
            "return { buffer = { fallback_factor = 1 } }",
            "buffer.fallback_factor",
            r#"OutOfRange { value: 1.0, bound: "2 to 8" }"#,
        ),
        (
            "return { buffer = { fallback_factor = 9 } }",
            "buffer.fallback_factor",
            r#"OutOfRange { value: 9.0, bound: "2 to 8" }"#,
        ),
        (
            "return { buffer = { fallback_factor = 2.5 } }",
            "buffer.fallback_factor",
            r#"WrongType { .. }"#,
        ),
        (
            "return { buffer = { size = 2048 } }",
            "",
            r#"BufferSize { size: 2048, max: 1024 }"#,
        ),
    ] {
        let error = inner(user(source).expect_err(source));
        let got = format!("{:?}", error.kind());
        assert_eq!(fields(&error).join("."), path, "{source}");
        assert!(matches_debug(&got, expected), "{source}: {got}");
    }
}
