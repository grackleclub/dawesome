use super::*;

#[test]
fn zero_leaves_the_buffer_to_the_platform() {
    let config = user("return { buffer = { size = 0, max = 1024, fallback_factor = 2 } }").unwrap();
    assert_eq!(config.buffer.size, None);
    // the platform's size steps from whatever it turns out to be
    assert_eq!(config.buffer.ladder(256), [256, 512, 1024]);
}

#[test]
fn the_buffer_size_is_read() {
    assert_eq!(
        user("return { buffer = { size = 128, max = 1024 } }")
            .unwrap()
            .buffer
            .size,
        Some(128)
    );
}

#[test]
fn the_ladder_doubles_from_the_size_up_to_max() {
    let config =
        user("return { buffer = { size = 48, max = 1024, fallback_factor = 2 } }").unwrap();
    assert_eq!(config.buffer.ladder(48), [48, 96, 192, 384, 768]);
    let config = user("return { buffer = { size = 64, max = 512, fallback_factor = 2 } }").unwrap();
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
    let error = inner(user("return { buffer = { size = 2048, max = 1024 } }").unwrap_err());
    assert!(
        matches!(
            error.kind(),
            ErrorKind::BufferSize {
                size: 2048,
                max: 1024,
                origin: BufferOrigin::Settings,
            }
        ),
        "{error:?}"
    );
}

#[test]
fn the_flag_wins_over_the_env_over_settings_over_the_default() {
    let set = user("return { buffer = { size = 128, max = 1024 } }")
        .unwrap()
        .buffer;
    let size = |flag, env| buffer(set.clone(), flag, env).unwrap().size;
    assert_eq!(size(Some(64), Some("256")), Some(64));
    assert_eq!(size(None, Some("256")), Some(256));
    assert_eq!(size(None, None), Some(128));
    // with nothing set, the built-in size stands, whatever it is
    let stock = resolve(None, None).unwrap().buffer;
    let built_in = stock.size;
    assert_eq!(buffer(stock, None, None).unwrap().size, built_in);
}

#[test]
fn zero_from_the_flag_leaves_the_buffer_to_the_platform() {
    let set = user("return { buffer = { size = 128, max = 1024 } }")
        .unwrap()
        .buffer;
    assert_eq!(buffer(set, Some(0), None).unwrap().size, None);
}

#[test]
fn an_empty_env_is_unset() {
    let set = user("return { buffer = { size = 128, max = 1024 } }")
        .unwrap()
        .buffer;
    assert_eq!(buffer(set, None, Some("")).unwrap().size, Some(128));
}

#[test]
fn each_source_is_bounded_by_max() {
    let set = user("return { buffer = { max = 512 } }").unwrap().buffer;
    let past = [
        (buffer(set.clone(), Some(1024), None), BufferOrigin::Flag),
        (buffer(set.clone(), None, Some("1024")), BufferOrigin::Env),
    ];
    for (result, origin) in past {
        let error = result.unwrap_err();
        assert!(
            matches!(
                error.kind(),
                ErrorKind::BufferSize { size: 1024, max: 512, origin: o } if *o == origin
            ),
            "{error:?}"
        );
    }
    assert_eq!(buffer(set, Some(512), None).unwrap().size, Some(512));
}

#[test]
fn an_env_that_is_not_frames_fails() {
    let set = resolve(None, None).unwrap().buffer;
    for value in ["-1", "fast", "2.5"] {
        let error = buffer(set.clone(), None, Some(value)).unwrap_err();
        assert!(
            matches!(error.kind(), ErrorKind::BufferEnv { value: v } if v == value),
            "{error:?}"
        );
    }
}

#[test]
fn the_source_is_where_the_size_came_from() {
    let set = user("return { buffer = { size = 128, max = 1024 } }")
        .unwrap()
        .buffer;
    let source = |flag, env| buffer(set.clone(), flag, env).unwrap().origin;
    assert_eq!(source(Some(64), Some("256")), BufferOrigin::Flag);
    assert_eq!(source(None, Some("256")), BufferOrigin::Env);
    assert_eq!(source(None, None), BufferOrigin::Settings);
    let stock = resolve(None, None).unwrap().buffer;
    assert_eq!(
        buffer(stock, None, None).unwrap().origin,
        BufferOrigin::Settings
    );
}

#[test]
fn the_source_field_values() {
    assert_eq!(BufferOrigin::Flag.name(), "flag");
    assert_eq!(BufferOrigin::Env.name(), "env");
    assert_eq!(BufferOrigin::Settings.name(), "settings.lua");
}
