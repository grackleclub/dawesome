use super::*;

#[test]
fn an_unknown_stream_names_the_streams() {
    let error = user(&current("tui = { source = { stream = 'output' } }")).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::UnknownStream { stream, expected }
            if stream == "\"output\"" && expected == "synth.input.audio, synth.output.audio"),
        "{:?}",
        error.kind()
    );
}

#[test]
fn an_old_file_that_still_fails_says_it_is_out_of_date() {
    let error = user("return { tui = { source = { stream = 'nope' } } }").unwrap_err();
    let ErrorKind::ConfigOutdated { name, source } = error.kind() else {
        panic!("{:?}", error.kind());
    };
    assert_eq!(name, "test");
    assert!(
        matches!(source.kind(), ErrorKind::UnknownStream { stream, .. } if stream == "\"nope\""),
        "{:?}",
        source.kind()
    );
    let error = user(&current("tui = { source = { stream = 'nope' } }")).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::UnknownStream { .. }),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_constant_is_known_by_identity_not_by_shape() {
    let error = user(&current("tui = { source = { stream = {} } }")).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::UnknownStream { stream, .. } if stream == "a table"),
        "{:?}",
        error.kind()
    );
    let config = user(&current(
        "tui = { source = { stream = synth.input.audio } }",
    ))
    .unwrap();
    assert_eq!(config.tui.source_stream, StreamName::InputAudio);
}
