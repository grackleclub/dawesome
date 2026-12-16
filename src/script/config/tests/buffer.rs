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
fn a_custom_fallback_builds_its_own_ladder() {
    let config = user(
        "return { buffer = { size = 32, max = 200, fallback = function(n) return n + 48 end } }",
    )
    .unwrap();
    assert_eq!(config.buffer.ladder(32), [32, 80, 128, 176]);
}

#[test]
fn a_bad_fallback_fails_the_load_naming_it() {
    for (source, path, expected) in [
        (
            "return { buffer = { size = 48, fallback = function(n) return n end } }",
            "",
            r#"BufferFallback { at: 1, got: "1" }"#,
        ),
        (
            "return { buffer = { size = 48, fallback = function(n) return n + 0.5 end } }",
            "",
            r#"BufferFallback { at: 1, got: "1.5" }"#,
        ),
        (
            "return { buffer = { size = 48, fallback = function(n) return 'more' end } }",
            "",
            r#"BufferFallback { at: 1, got: "a string" }"#,
        ),
        (
            "return { buffer = { size = 48, fallback = function(n) error('no') end } }",
            "",
            r#"BufferFallbackRun { at: 1, .. }"#,
        ),
        (
            "return { buffer = { size = 2048 } }",
            "",
            r#"BufferSize { size: 2048, max: 1024 }"#,
        ),
        (
            "return { buffer = { fallback = 2 } }",
            "buffer.fallback",
            r#"WrongType { expected: "a function", got: "2" }"#,
        ),
    ] {
        let error = inner(user(source).expect_err(source));
        let got = format!("{:?}", error.kind());
        assert_eq!(fields(&error).join("."), path, "{source}");
        assert!(matches_debug(&got, expected), "{source}: {got}");
    }
}
