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
fn the_fallback_factor_is_bounded_two_to_eight() {
    for factor in [2, 8] {
        let source = format!("return {{ buffer = {{ fallback_factor = {factor} }} }}");
        assert_eq!(user(&source).unwrap().buffer.factor, factor);
    }
    for factor in [1, 9] {
        let source = format!("return {{ buffer = {{ fallback_factor = {factor} }} }}");
        let error = inner(user(&source).expect_err(&source));
        assert_eq!(fields(&error).join("."), "buffer.fallback_factor");
        assert!(
            matches!(error.kind(), ErrorKind::OutOfRange { value, .. } if *value == f64::from(factor)),
            "{error:?}"
        );
    }
}

#[test]
fn a_fractional_fallback_factor_is_the_wrong_type() {
    let error = inner(user("return { buffer = { fallback_factor = 2.5 } }").unwrap_err());
    assert_eq!(fields(&error).join("."), "buffer.fallback_factor");
    assert!(
        matches!(error.kind(), ErrorKind::WrongType { .. }),
        "{error:?}"
    );
}

#[test]
fn a_size_past_max_fails_the_load() {
    let error = inner(user("return { buffer = { size = 2048 } }").unwrap_err());
    assert!(
        matches!(
            error.kind(),
            ErrorKind::BufferSize {
                size: 2048,
                max: 1024
            }
        ),
        "{error:?}"
    );
}
